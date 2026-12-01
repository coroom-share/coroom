use std::sync::Arc;

use coroom_capture::{CaptureError, CapturedFrame, Capturer};
use coroom_codec::{CodecError, EncoderSet};
use coroom_input::InputSink;
use crossbeam_channel::bounded;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use super::gate::KeyframeGate;
use super::links::Links;
use super::run::host_main;
use super::send::send_loop;
use super::sound::{AudioInfo, start_audio};
use crate::SessionError;
use crate::loopback::{
    CHANNEL_CAPACITY, Compressed, EncodeControl, LoopbackConfig, PipelineError, capture_loop,
    encode_loop, spawn_stage,
};
use crate::remote::input::HostInput;
use crate::remote::{Command, Core, HostAudio, RemoteConfig, Started, lock};

fn media(err: PipelineError) -> SessionError {
    SessionError::Media(err.to_string())
}

fn unsupported(message: String) -> SessionError {
    media(PipelineError::Codec(CodecError::Unsupported(message)))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn start(
    core: &Arc<Core>,
    config: RemoteConfig,
    mut capturer: Box<dyn Capturer>,
    encoders: EncoderSet,
    video: LoopbackConfig,
    sink: Box<dyn InputSink>,
    host_audio: Option<HostAudio>,
    handle: &Handle,
    commands: mpsc::UnboundedReceiver<Command>,
) -> Result<Started, SessionError> {
    let video = LoopbackConfig {
        width: video.width & !1,
        height: video.height & !1,
        ..video
    };
    if video.width == 0 || video.height == 0 || video.fps == 0 || video.bitrate_kbps == 0 {
        return Err(unsupported(format!(
            "the video needs at least 2×2 pixels, fps and bitrate, not {}×{} at {} fps and {} \
             kbit/s",
            video.width, video.height, video.fps, video.bitrate_kbps
        )));
    }
    if encoders.is_empty() {
        return Err(unsupported(
            "no encoder is available with the given options".into(),
        ));
    }
    let target = capturer
        .targets()
        .map_err(|err| media(PipelineError::Capture(err)))?
        .into_iter()
        .next()
        .ok_or_else(|| {
            media(PipelineError::Capture(CaptureError::Unsupported(
                "there is nothing to capture".into(),
            )))
        })?;
    let gpu = capturer.set_gpu_frames(video.gpu_frames(&encoders.gpu_input()));
    capturer.set_options(video.capture_options());
    *lock(&core.capture_setup) = Some((gpu, video.capture_options()));
    capturer
        .start(&target)
        .map_err(|err| media(PipelineError::Capture(err)))?;

    let links = Arc::new(std::sync::Mutex::new(Links::default()));
    let encode = Arc::new(EncodeControl::new(crate::remote::start_kbps(
        video.bitrate_kbps,
    )));
    let gate = Arc::new(KeyframeGate::default());
    let (input, inject_thread) = HostInput::start(core, sink)?;
    *lock(&core.host_input) = Some(Arc::clone(&input));
    let (raw_tx, raw_rx) = bounded::<CapturedFrame>(CHANNEL_CAPACITY);
    let (enc_tx, enc_rx) = bounded::<Compressed>(CHANNEL_CAPACITY);
    let shared = Arc::clone(&core.shared);
    let mut threads = Vec::with_capacity(4);
    threads.push(("inject", inject_thread));

    {
        let (shared, ledger, evict) = (
            Arc::clone(&shared),
            Arc::clone(&core.ledger),
            raw_rx.clone(),
        );
        let handle = spawn_stage(&core.shared, "capture", move || {
            capture_loop(capturer, raw_tx, evict, &shared, &ledger)
        })
        .map_err(media)?;
        threads.push(("capture", handle));
    }
    {
        let (shared, ledger, encode) = (
            Arc::clone(&shared),
            Arc::clone(&core.ledger),
            Arc::clone(&encode),
        );
        let handle = spawn_stage(&core.shared, "encode", move || {
            encode_loop(None, raw_rx, enc_tx, &shared, &ledger, Some(&encode))
        })
        .map_err(media)?;
        threads.push(("encode", handle));
    }
    {
        let (core, links, handle, gate) = (
            Arc::clone(core),
            Arc::clone(&links),
            handle.clone(),
            Arc::clone(&gate),
        );
        let frames = video.frames;
        let thread = spawn_stage(&core.shared.clone(), "send", move || {
            send_loop(&core, &enc_rx, &links, &handle, frames, &gate)
        })
        .map_err(media)?;
        threads.push(("send", thread));
    }

    let audio_info = match host_audio {
        Some(host_audio) => start_audio(core, &links, host_audio, &mut threads)?,
        None => AudioInfo::default(),
    };

    let main = handle.spawn(host_main(
        Arc::clone(core),
        config,
        video,
        encoders,
        links,
        encode,
        gate,
        input,
        audio_info,
        commands,
    ));
    Ok(Started { main, threads })
}
