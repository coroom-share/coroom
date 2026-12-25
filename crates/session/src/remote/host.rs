mod attach;
mod blob;
mod chat;
mod chat_image;
mod codec;
mod commands;
mod connect;
mod control;
mod ctx;
mod cursor;
mod encoder;
mod gate;
mod keyframe;
mod links;
mod main_loop;
mod members;
mod probe;
mod rate;
mod restart;
mod room;
mod room_join;
mod room_leave;
mod room_signal;
mod run;
mod send;
mod server_loss;
mod setup;
mod sound;
mod stall;
mod start;
#[cfg(test)]
mod tests;
mod video;
mod voice;

use std::time::Duration;

use coroom_transport::TransportError;
use coroom_transport::crypto::MlsError;
use coroom_transport::media::MAX_REPAIR_RATIO;
use coroom_transport::proto::control::{ControlMessage, MEMBER_NAME_MAX};
use coroom_transport::proto::signal::SignalMessage;
use coroom_transport::signal::SignalSender;

pub(crate) use start::start;

use crate::{Permissions, SessionError};

pub(crate) fn truncate_name(name: &str) -> String {
    let mut end = name.len().min(MEMBER_NAME_MAX);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_owned()
}

pub(crate) fn signal_error(err: TransportError) -> SessionError {
    match err {
        TransportError::Rejected { message, .. } => SessionError::Rejected(message),
        other => SessionError::Network(format!("could not connect to the server: {other}")),
    }
}

fn frame_interval(fps: u32) -> Duration {
    Duration::from_secs_f64(1.0 / f64::from(fps.max(1)))
}

fn relay_video_max_kbps(max: u32, cap: u32) -> u32 {
    if cap == 0 {
        return max;
    }
    let video = (f64::from(cap) / (1.0 + MAX_REPAIR_RATIO)).floor() as u32;
    max.min(video.max(1))
}

fn permissions_message(permissions: Permissions) -> ControlMessage {
    ControlMessage::InputPermissions {
        keyboard_mouse: permissions.keyboard_mouse,
        gamepad_slot: permissions.gamepad_slot,
    }
}

fn network(what: &str) -> impl Fn(TransportError) -> SessionError + '_ {
    move |err| SessionError::Network(format!("{what}: {err}"))
}

fn crypto(what: &str) -> impl Fn(MlsError) -> SessionError + '_ {
    move |err| SessionError::Crypto(format!("{what}: {err}"))
}

async fn send(signal: &SignalSender, message: SignalMessage) -> Result<(), SessionError> {
    signal.send(&message).await.map_err(network("signalling"))
}
