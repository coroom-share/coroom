mod establish;
mod quality;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use coroom_transport::PublicKey;
use coroom_transport::connect::ExtraCandidates;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::{Endpoint, PeerConnection};

use super::super::{Core, SessionEvent, lock};
use super::audio::audio_receiver;
use super::control::control_loop;
use super::cursor::control_datagrams;
use super::images::fetch_images;
use super::media::{capabilities, media_loop};
use super::{FrameQueue, network};
use crate::loopback::DecodeControl;
use crate::remote::{SessionWarning, Trouble};
use crate::{SessionError, SessionState};

pub(super) struct Dial {
    pub(super) host_pk: PublicKey,
    pub(super) candidates: Vec<SocketAddr>,
    pub(super) relay: Option<SocketAddr>,
    pub(super) force_relay: bool,
    pub(super) punch_timeout: Duration,
    pub(super) probe: Duration,
}

pub(super) async fn receive(
    core: &Arc<Core>,
    endpoint: Endpoint,
    dial: Dial,
    frames: &FrameQueue,
    decode: Arc<DecodeControl>,
    extra: ExtraCandidates,
) -> Result<(), SessionError> {
    let probe = dial.probe;
    let (established, reply, control_rx, receiver) =
        establish::establish(core, endpoint, dial, extra).await?;
    let connection = established.connection.clone();
    let playing = Arc::new(AtomicBool::new(false));
    let has_audio = lock(&core.audio_tx).is_some();
    let audio_task = has_audio
        .then(|| audio_receiver(core, connection.clone(), Arc::clone(&playing)))
        .and_then(|reader| {
            reader
                .map_err(|err| core.warn_with(SessionWarning::AudioFailed, err))
                .ok()
        });
    core.set_state(SessionState::Active);
    core.emit(SessionEvent::Connected {
        path: established.path,
        remote: connection.remote_address(),
    });
    core.emit(SessionEvent::Candidates {
        guest: None,
        candidates: established.candidates,
        relay_reason: established.relay_reason,
    });
    if core.reconnect_attempts.swap(0, Ordering::AcqRel) > 0 {
        core.emit(SessionEvent::Reconnected {
            path: established.path,
        });
        core.trouble(Trouble::ConnectionLost, false);
    }
    let caps = capabilities(&decode);
    let control_task = tokio::spawn(control_loop(
        Arc::clone(core),
        control_rx,
        Arc::clone(&receiver),
        Arc::clone(&decode),
    ));
    if let Err(err) = reply.send(&caps.to_message()) {
        control_task.abort();
        if let Some(task) = &audio_task {
            task.stop();
        }
        connection.close("capabilities");
        return Err(network("capabilities")(err));
    }
    let quality_task = quality::spawn(core, &receiver, &connection, probe);
    let datagram_task = tokio::spawn(control_datagrams(Arc::clone(core), connection.clone()));
    let images_task = tokio::spawn(fetch_images(Arc::clone(core), connection.clone()));
    playing.store(true, Ordering::Release);
    let input_task = spawn_input(core, &connection, &receiver);
    let result = media_loop(core, &connection, &receiver, &reply, frames, &decode).await;
    input_task.abort();
    quality_task.abort();
    datagram_task.abort();
    images_task.abort();
    lock(&core.images.shelf).interrupted();
    if let Some(task) = &audio_task {
        task.stop();
    }
    lock(&core.link).control = None;
    core.guest_input.set_sender(None);
    control_task.abort();
    let _ = reply.send(&ControlMessage::Bye);
    connection.close("end");
    result
}

fn spawn_input(
    core: &Arc<Core>,
    connection: &PeerConnection,
    receiver: &Arc<coroom_transport::media::MediaReceiver>,
) -> tokio::task::JoinHandle<()> {
    let (core, connection, receiver) = (Arc::clone(core), connection.clone(), Arc::clone(receiver));
    tokio::spawn(async move {
        if let Err(err) = super::super::input::open_guest_input(&core, &connection, &receiver).await
        {
            core.warn_with(SessionWarning::InputFailed, err);
        }
    })
}
