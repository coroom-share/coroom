mod codec;
mod input;
mod members;
mod timings;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_transport::media::MediaReceiver;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::Track;
use coroom_transport::proto::signal::is_valid_room_code;
use coroom_transport::quic::ControlReceiver;
use tracing::debug;

pub(crate) use codec::select_codec;

use super::super::chat::{kind_of, on_host_message};
use super::super::negotiate::shape_from_message;
use super::super::{Core, SessionEvent, lock};
use super::cursor::cursor_datagrams_fresh;
use crate::loopback::DecodeControl;

pub(super) async fn control_loop(
    core: Arc<Core>,
    mut control: ControlReceiver,
    receiver: Arc<MediaReceiver>,
    decode: Arc<DecodeControl>,
) {
    let mut codec = codec::CodecState::default();
    let mut timings = timings::Timings::default();
    while let Ok(Some(message)) = control.recv().await {
        let Some(message) = receiver.handle_control(message) else {
            continue;
        };
        match message {
            ControlMessage::FrameTiming {
                track: Track::Video,
                group,
                captured_us,
                encoded_us,
                encrypted_us,
                sent_us,
            } => {
                timings.push(group, [captured_us, encoded_us, encrypted_us, sent_us]);
                timings.flush(&receiver, &core);
            }
            ControlMessage::TargetBitrate { kbps } => lock(&core.link).target_kbps = kbps,
            message @ ControlMessage::CodecSelected { .. } => {
                codec.on_selected(&core, &receiver, &decode, message);
            }
            ControlMessage::Cursor {
                x,
                y,
                visible,
                shape_id,
            } => {
                if !cursor_datagrams_fresh(&core, Instant::now()) {
                    core.shared.set_cursor(coroom_capture::CursorState {
                        x,
                        y,
                        visible,
                        shape_id,
                    });
                }
            }
            ControlMessage::CursorShape {
                shape_id,
                width,
                height,
                hotspot_x,
                hotspot_y,
                rgba,
            } => {
                match shape_from_message(shape_id, (width, height), (hotspot_x, hotspot_y), rgba) {
                    Some(shape) => {
                        core.shared.remember_shape(shape);
                    }
                    None => debug!(shape_id, "invalid cursor shape; ignored"),
                }
            }
            ControlMessage::AudioConfig {
                track,
                sample_rate,
                channels,
                frame_ms,
                bitrate,
            } => debug!(
                ?track,
                sample_rate, channels, frame_ms, bitrate, "host audio format"
            ),
            ControlMessage::VoicePermission { allowed } => {
                core.audio.set_voice_allowed(allowed);
            }
            ControlMessage::HandoffOffer => core.emit(SessionEvent::HandoffOffered),
            ControlMessage::HandoffCancel => core.emit(SessionEvent::HandoffCancelled),
            ControlMessage::MoveToRoom { code, host_name } if is_valid_room_code(&code) => {
                core.emit(SessionEvent::MoveToRoom { code, host_name });
            }
            ControlMessage::Sharing { active } => {
                debug!(active, "the host started or stopped sharing");
                core.host_sharing.store(active, Ordering::Release);
                core.emit(SessionEvent::Sharing(active));
            }
            ControlMessage::VoiceState { guest, speaking } => {
                core.audio.set_talker(guest, speaking);
            }
            ControlMessage::Members { members } => members::on_members(&core, members),
            message @ (ControlMessage::Chat(_)
            | ControlMessage::ChatHistory(_)
            | ControlMessage::ChatClear(_)) => {
                if let Some((kind, sealed)) = kind_of(&message) {
                    on_host_message(&core, kind, sealed);
                }
            }
            ControlMessage::Bye => break,
            message => input::on_message(&core, message),
        }
    }
}
