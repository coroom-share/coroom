use std::time::{Duration, Instant};

use coroom_codec::{Codec, DecoderBackend, RawFrame, VideoFormat, decoder_label};

use super::{FALLBACK_ERRORS, FALLBACK_STALL};
use crate::latency::LatencyLedger;

pub(super) const DECODER_RETRY: Duration = Duration::from_millis(250);

#[derive(Debug, Default)]
pub(super) struct DecodeHealth {
    keyframes: u32,
    errors: u32,
    since: Option<Instant>,
}

impl DecodeHealth {
    pub(super) fn failed(&mut self, keyframe: bool, error: bool, now: Instant) {
        if keyframe {
            self.keyframes += 1;
            self.since.get_or_insert(now);
        }
        if error && self.keyframes > 0 {
            self.errors += 1;
        }
    }

    pub(super) fn broken(&self, now: Instant) -> bool {
        self.errors >= FALLBACK_ERRORS
            || (self.keyframes >= 2
                && self
                    .since
                    .is_some_and(|since| now.saturating_duration_since(since) >= FALLBACK_STALL))
    }
}

pub(super) fn set_decoder_label(
    ledger: &LatencyLedger,
    codec: Codec,
    format: VideoFormat,
    backend: DecoderBackend,
) {
    let suffix = if format.is_default() {
        String::new()
    } else {
        format!(" · {format}")
    };
    ledger.set_video(format!(
        "{codec} · decoded by {}{suffix}",
        decoder_label(codec, backend)
    ));
}

pub(super) fn resized(last: &mut Option<(u32, u32)>, image: &RawFrame) -> bool {
    let size = (image.width, image.height);
    let changed = last.is_some_and(|known| known != size);
    *last = Some(size);
    changed
}
