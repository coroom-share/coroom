use std::sync::Arc;

use coroom_transport::PeerConnection;
use coroom_transport::media::{DEFAULT_SOURCE, MediaSender};
use coroom_transport::proto::control::{ControlMessage, parse_control_datagram};
use coroom_transport::proto::media::Track;
use coroom_transport::proto::signal::is_valid_room_code;
use coroom_transport::quic::{ControlReceiver, ControlSender};
use tracing::debug;

use super::codec::renegotiate;
use super::ctx::HostCtx;
use super::keyframe::keyframe_request;
use crate::GuestId;
use crate::remote::SessionWarning;
use crate::remote::negotiate::GuestCapabilities;
use crate::remote::{SessionEvent, lock};

pub(super) async fn control_datagrams(
    ctx: Arc<HostCtx>,
    guest: GuestId,
    connection: PeerConnection,
    sender: Arc<MediaSender>,
) {
    while let Ok(datagram) = connection.read_control_datagram().await {
        let message = match parse_control_datagram(&datagram) {
            Ok(message) => message,
            Err(err) => {
                debug!(error = %err, "invalid control datagram");
                continue;
            }
        };
        if video_request_while_paused(&ctx, guest, &message) {
            continue;
        }
        match message {
            ControlMessage::Nack {
                track,
                group,
                missing,
            } => {
                sender.on_nack(track, group, &missing);
            }
            ControlMessage::KeyframeRequest { group } => {
                keyframe_request(&ctx, group, connection.rtt());
            }
            ControlMessage::Feedback(feedback) => {
                sender.on_feedback(&feedback);
            }
            _ => {}
        }
    }
}

fn video_request_while_paused(ctx: &HostCtx, guest: GuestId, message: &ControlMessage) -> bool {
    let video = matches!(
        message,
        ControlMessage::Nack {
            track: Track::Video,
            ..
        } | ControlMessage::KeyframeRequest { .. }
    );
    video && lock(&ctx.links).misses_video(guest)
}

pub(super) async fn control_reader(
    ctx: Arc<HostCtx>,
    guest: GuestId,
    mut receiver: ControlReceiver,
    sender: Arc<MediaSender>,
    reply: ControlSender,
) {
    while let Ok(Some(message)) = receiver.recv().await {
        if video_request_while_paused(&ctx, guest, &message) {
            continue;
        }
        match sender.handle_control(message, &reply) {
            Some(ControlMessage::KeyframeRequest { group }) => {
                keyframe_request(&ctx, group, sender.connection().rtt());
            }
            Some(ControlMessage::Capabilities(caps)) => {
                on_capabilities(&ctx, guest, GuestCapabilities::from_wire(&caps));
            }
            Some(ControlMessage::VoiceState { speaking, .. }) => {
                let allowed = lock(&ctx.core.guests)
                    .get(&guest)
                    .is_some_and(|status| status.permissions.voice);
                ctx.voice_state(guest, speaking && allowed);
            }
            Some(ControlMessage::ProbeResult { .. }) => on_probe_result(&ctx, guest, &sender),
            Some(ControlMessage::Chat(sealed)) => ctx.chat_from_guest(guest, &sealed).await,
            Some(ControlMessage::VideoPaused { paused }) => ctx.set_video_paused(guest, paused),
            Some(ControlMessage::HandoffReply { code }) => {
                let code = code.filter(|code| is_valid_room_code(code));
                ctx.core.emit(SessionEvent::HandoffReply { guest, code });
            }
            Some(ControlMessage::Bye) => break,
            _ => {}
        }
    }
    ctx.detach(guest, &sender);
    sender.connection().close("end");
    debug!(guest = guest.0, "guest control stream closed");
}

fn on_capabilities(ctx: &Arc<HostCtx>, guest: GuestId, caps: GuestCapabilities) {
    debug!(guest = guest.0, ?caps, "guest capabilities");
    let video = ctx.video();
    let (w, h, fps) = (video.width, video.height, video.fps);
    if w > caps.max_width || h > caps.max_height || fps > caps.max_fps {
        ctx.core.warn_with(
            SessionWarning::GuestVideoLimit {
                who: ctx.core.guest_name(guest),
                width: caps.max_width,
                height: caps.max_height,
                fps: caps.max_fps,
            },
            format_args!("{w}×{h} at {fps} is being sent"),
        );
    }
    if let Some(status) = lock(&ctx.core.guests).get_mut(&guest) {
        status.can_host = caps.can_host;
    }
    lock(&ctx.guest_caps).insert(guest, caps);
    let ctx = Arc::clone(ctx);
    tokio::spawn(async move { renegotiate(&ctx, Some(guest)).await });
}

fn on_probe_result(ctx: &HostCtx, guest: GuestId, sender: &MediaSender) {
    let Some(outcome) = sender.probe(DEFAULT_SOURCE) else {
        return;
    };
    let Some(kbps) = outcome.kbps() else {
        return;
    };
    let changed = lock(&ctx.core.guests)
        .get_mut(&guest)
        .is_some_and(|status| status.link_kbps.replace(kbps) != Some(kbps));
    if changed {
        debug!(guest = guest.0, kbps, lost = outcome.lost(), "link probe");
        ctx.core.emit(SessionEvent::LinkProbe {
            guest: Some(guest),
            kbps,
            lost: outcome.lost(),
            sent: outcome.sent,
        });
    }
}
