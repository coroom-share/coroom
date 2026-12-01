use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_codec::{Codec, VideoFormat};
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::quic::ControlSender;
use tracing::debug;

use super::ctx::HostCtx;
use super::frame_interval;
use super::gate::KeyframeDecision;
use super::links::VideoState;
use crate::GuestId;
use crate::remote::lock;
use crate::remote::negotiate::{codec_to_wire, format_to_wire};
use crate::stats::bump;

pub(super) fn keyframe_request(ctx: &Arc<HostCtx>, group: u32, rtt: Duration) {
    let interval = frame_interval(ctx.video().fps);
    let decision = ctx.gate.on_request(group, rtt, interval, Instant::now());
    debug!(group, ?decision, "keyframe request");
    keyframe_decision(ctx, decision);
}

fn keyframe_decision(ctx: &Arc<HostCtx>, decision: KeyframeDecision) {
    match decision {
        KeyframeDecision::Now => ctx.core.shared.request_keyframe(),
        KeyframeDecision::Later(wait) => {
            bump(&ctx.core.shared.counters.coalesced_requests);
            let ctx = Arc::clone(ctx);
            tokio::spawn(async move {
                tokio::time::sleep(wait).await;
                ctx.gate.fire_deferred(Instant::now());
                ctx.core.shared.request_keyframe();
            });
        }
        KeyframeDecision::Ignore => bump(&ctx.core.shared.counters.coalesced_requests),
    }
}

pub(super) fn resume_video(ctx: &Arc<HostCtx>, codec: Codec, format: VideoFormat, keyframe: bool) {
    let rtt = {
        let caps = lock(&ctx.guest_caps);
        let mut links = lock(&ctx.links);
        links
            .guests
            .iter_mut()
            .filter(|(id, link)| {
                link.video == VideoState::Resuming
                    && link.announced == Some((codec, format))
                    && caps.contains_key(id)
            })
            .map(|(id, link)| {
                debug!(
                    guest = id.0,
                    "video turned on: starts with the next keyframe"
                );
                link.video = VideoState::AwaitingKeyframe;
                link.sender.connection().rtt()
            })
            .max()
    };
    let Some(rtt) = rtt.filter(|_| keyframe) else {
        return;
    };
    let interval = frame_interval(ctx.video().fps);
    let decision = ctx.gate.on_resume(rtt, interval, Instant::now());
    keyframe_decision(ctx, decision);
}

pub(super) fn announce(ctx: &HostCtx, codec: Codec, format: VideoFormat, guest: Option<GuestId>) {
    let (chroma, color) = format_to_wire(format);
    let video = ctx.video();
    let (width, height) = ctx.stream_size();
    let message = ControlMessage::CodecSelected {
        codec: codec_to_wire(codec),
        width,
        height,
        fps: video.fps,
        chroma,
        color,
    };
    let controls: Vec<ControlSender> = lock(&ctx.links)
        .guests
        .iter_mut()
        .filter(|(id, _)| guest.is_none_or(|guest| guest == **id))
        .map(|(_, link)| {
            link.announced = Some((codec, format));
            link.control.clone()
        })
        .collect();
    for control in controls {
        let _ = control.send(&message);
    }
}
