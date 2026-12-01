use crate::remote::Trouble;
use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_transport::proto::media::Track;
use tracing::debug;

use super::super::super::{Core, SessionEvent};
use super::super::silent_video::Probe;
use super::{Media, capabilities};

pub(super) struct StallNotice<'a> {
    pub(super) core: &'a Core,
    pub(super) shown: bool,
}

impl StallNotice<'_> {
    fn show(&mut self, stalled: bool) {
        if self.shown != stalled {
            self.shown = stalled;
            self.core.emit(SessionEvent::VideoStalled(stalled));
            self.core.trouble(Trouble::NoVideo, stalled);
        }
    }
}

impl Drop for StallNotice<'_> {
    fn drop(&mut self) {
        self.show(false);
    }
}

impl Media<'_> {
    pub(super) fn probe_silent_video(&mut self, now: Instant, paused: bool, codec_known: bool) {
        let core = self.core;
        let watching = !paused && codec_known && core.host_sharing.load(Ordering::Acquire);
        if let Some(probe) = self.silent.poll(now, watching) {
            core.shared.request_keyframe();
            self.last_request = None;
            if probe == Probe::Renegotiate {
                self.receiver.resync(Track::Video);
                let _ = self.control.send(&capabilities(self.decode).to_message());
            }
            let silent_ms = self.silent.silence(now).as_millis() as u64;
            if self.silent.stalled() {
                tracing::warn!(
                    silent_ms,
                    ?probe,
                    datagrams = self.connection.datagrams_received(),
                    "video stalled: no video frame arrives while the session is alive"
                );
            } else {
                debug!(silent_ms, "no video frame: asking for a keyframe");
            }
        }
        self.stall.show(self.silent.stalled());
    }

    pub(super) fn video_arrived(&mut self, at: Instant, group: u32, keyframe: bool) {
        if self.silent.stalled() {
            tracing::info!(
                silent_ms = self.silent.silence(at).as_millis() as u64,
                group,
                keyframe,
                "video resumed"
            );
        }
        self.silent.on_frame(at);
        self.stall.show(false);
    }
}
