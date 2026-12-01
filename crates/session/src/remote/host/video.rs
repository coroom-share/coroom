use std::sync::Arc;
use std::sync::atomic::Ordering;

use coroom_transport::proto::control::ControlMessage;
use tracing::debug;

use super::codec::{negotiate, renegotiate};
use super::ctx::HostCtx;
use super::frame_interval;
use super::links::VideoState;
use crate::GuestId;
use crate::loopback::LoopbackConfig;
use crate::remote::SessionWarning;
use crate::remote::input::Job;
use crate::remote::{VideoChange, lock};

impl HostCtx {
    pub(super) fn change_video(self: &Arc<Self>, change: VideoChange) {
        if let Some(max) = change.max_kbps {
            let max = max.max(1);
            self.max_kbps.store(max, Ordering::Release);
            for link in lock(&self.links).guests.values() {
                link.sender
                    .set_max_kbps(self.link_max_kbps(&link.sender, max));
            }
            debug!(kbps = max, "maximum bitrate");
        }
        let mut reopen = false;
        if change.max_size.is_some() || change.fps.is_some() {
            reopen = self.resize(&change);
        }
        if let Some(encoders) = change.encoders {
            *lock(&self.encoders) = encoders;
            reopen = true;
        }
        if reopen {
            let ctx = Arc::clone(self);
            tokio::spawn(async move {
                ctx.current.lock().await.take();
                renegotiate(&ctx, None).await;
            });
        }
    }

    fn resize(&self, change: &VideoChange) -> bool {
        let captured = self.core.shared.captured_size();
        let (before, video) = {
            let mut video = lock(&self.video);
            let before = *video;
            if let Some((width, height)) = change.max_size {
                video.width = width;
                video.height = height;
            }
            if let Some(fps) = change.fps {
                video.fps = fps.max(1);
            }
            (before, *video)
        };
        if video == before {
            return false;
        }
        debug!(
            width = video.width,
            height = video.height,
            fps = video.fps,
            "maximum resolution and fps"
        );
        let options = video.capture_options();
        if let Some(setup) = lock(&self.core.capture_setup).as_mut() {
            setup.1 = options;
        }
        self.core.shared.set_capture_options(options);
        let links = lock(&self.links);
        if video.fps != before.fps {
            let interval = frame_interval(video.fps);
            for sender in links.senders() {
                sender.set_frame_interval(interval);
            }
        }
        let stream = |video: &LoopbackConfig| match captured {
            Some(captured) => video.stream_size(captured),
            None => (video.width, video.height),
        };
        let (width, height) = stream(&video);
        if (width, height) != stream(&before) {
            let message = ControlMessage::HostFrameSize { width, height };
            for (_, control) in links.guest_controls() {
                let _ = control.send(&message);
            }
        }
        drop(links);
        self.warn_over_capabilities(video);
        true
    }

    fn warn_over_capabilities(&self, video: LoopbackConfig) {
        let (w, h, fps) = (video.width, video.height, video.fps);
        let over: Vec<(GuestId, u32, u32, u32)> = lock(&self.guest_caps)
            .iter()
            .filter(|(_, caps)| w > caps.max_width || h > caps.max_height || fps > caps.max_fps)
            .map(|(guest, caps)| (*guest, caps.max_width, caps.max_height, caps.max_fps))
            .collect();
        for (guest, width, height, max_fps) in over {
            self.core.warn_with(
                SessionWarning::GuestVideoLimit {
                    who: self.core.guest_name(guest),
                    width,
                    height,
                    fps: max_fps,
                },
                format_args!("{w}×{h} at {fps} is being sent"),
            );
        }
    }

    pub(super) fn set_video_paused(self: &Arc<Self>, guest: GuestId, paused: bool) {
        let changed = match lock(&self.links).guests.get_mut(&guest) {
            Some(link) if paused && link.video != VideoState::Paused => {
                link.video = VideoState::Paused;
                true
            }
            Some(link) if !paused && link.video == VideoState::Paused => {
                link.video = VideoState::Resuming;
                true
            }
            _ => false,
        };
        if !changed {
            return;
        }
        if let Some(status) = lock(&self.core.guests).get_mut(&guest) {
            status.video_paused = paused;
        }
        tracing::info!(
            guest = guest.0,
            paused,
            "the guest turned the video {}",
            if paused { "off" } else { "on" }
        );
        self.input.job(Job::VideoPaused { guest, paused });
        self.update_active();
        let ctx = Arc::clone(self);
        tokio::spawn(async move {
            if paused {
                negotiate(&ctx, None, false).await;
            } else {
                negotiate(&ctx, Some(guest), true).await;
            }
        });
    }
}
