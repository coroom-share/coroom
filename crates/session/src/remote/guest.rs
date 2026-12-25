mod audio;
mod control;
mod cursor;
mod images;
mod join;
mod join_failure;
mod lifecycle;
mod media;
mod receive;
mod room;
mod run;
mod silent_video;
mod upload;
mod watch;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use coroom_codec::DecoderSet;
use crossbeam_channel::{Receiver, Sender, bounded};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

pub(crate) use control::select_codec;
pub use join_failure::JoinFailure;
pub(crate) use upload::{Upload, upload_image};

use super::audio::GuestAudio;
use super::{Command, Core, RemoteConfig, Started, lock};
use crate::SessionError;
use crate::loopback::{
    CHANNEL_CAPACITY, Compressed, DecodeControl, FrameSink, PipelineError, decode_loop,
    present_loop, spawn_stage,
};

const DISCONNECT_GRACE: Duration = Duration::from_secs(1);

const KEYFRAME_REQUEST_PERIOD: Duration = Duration::from_millis(250);

const DECODE_QUEUE_CAPACITY: usize = 16;

const MAX_PENDING_TIMINGS: usize = 512;

type FrameQueue = (Sender<Compressed>, Receiver<Compressed>);

type Threads = Vec<(&'static str, std::thread::JoinHandle<()>)>;

fn spawn_error(err: PipelineError) -> SessionError {
    SessionError::Media(err.to_string())
}

fn network(what: &str) -> impl Fn(coroom_transport::TransportError) -> SessionError + '_ {
    move |err| SessionError::Network(format!("{what}: {err}"))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn start(
    core: &Arc<Core>,
    config: RemoteConfig,
    code: String,
    decoders: DecoderSet,
    sink: Box<dyn FrameSink>,
    frames: Option<u64>,
    guest_audio: Option<GuestAudio>,
    handle: &Handle,
    commands: mpsc::UnboundedReceiver<Command>,
) -> Result<Started, SessionError> {
    if decoders.is_empty() {
        return Err(SessionError::Media(
            "no decoder is available with the given options".into(),
        ));
    }
    let decode = Arc::new(
        DecodeControl::new(decoders)
            .accepting(config.accept_yuv444, config.accept_hdr)
            .hosting(config.can_host),
    );
    if core.software_decoder.load(Ordering::Acquire) {
        decode.set_software_only(true);
        decode.take_pending();
    }
    *lock(&core.decode) = Some(Arc::clone(&decode));
    let (rcv_tx, rcv_rx) = bounded::<Compressed>(DECODE_QUEUE_CAPACITY);
    let (dec_tx, dec_rx) = bounded(CHANNEL_CAPACITY);
    let mut threads = Threads::with_capacity(2);
    {
        let (shared, ledger, evict, rcv_rx, decode) = (
            Arc::clone(&core.shared),
            Arc::clone(&core.ledger),
            dec_rx.clone(),
            rcv_rx.clone(),
            Arc::clone(&decode),
        );
        let handle = spawn_stage(&core.shared, "decode", move || {
            decode_loop(None, rcv_rx, dec_tx, evict, &shared, &ledger, Some(&decode))
        })
        .map_err(spawn_error)?;
        threads.push(("decode", handle));
    }
    {
        let (shared, ledger) = (Arc::clone(&core.shared), Arc::clone(&core.ledger));
        let handle = spawn_stage(&core.shared, "present", move || {
            present_loop(sink, dec_rx, frames, &shared, &ledger)
        })
        .map_err(spawn_error)?;
        threads.push(("present", handle));
    }
    if let Some(guest_audio) = guest_audio {
        audio::start_audio(core, guest_audio, &mut threads)?;
    }
    let main = handle.spawn(lifecycle::guest_main(
        Arc::clone(core),
        config,
        code,
        (rcv_tx, rcv_rx),
        decode,
        commands,
    ));
    Ok(Started { main, threads })
}
