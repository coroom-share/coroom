use std::time::Instant;

use coroom_codec::{EncodedSlice, VideoFormat, decoder_label};
use tracing::{debug, warn};

use super::health::{DECODER_RETRY, resized};
use super::{DecodeHealth, DecodeState, Step, set_decoder_label};
use crate::latency::{LatencyLedger, Stage};
use crate::loopback::{Compressed, Shared};
use crate::stats::bump;

impl DecodeState<'_> {
    pub(super) fn decode(
        &mut self,
        frame: Compressed,
        now: Instant,
        shared: &Shared,
        ledger: &LatencyLedger,
    ) -> Step {
        let Some(current) = self.decoder.as_mut() else {
            ledger.record_drop(Stage::Decoded);
            shared.request_keyframe();
            return Step::Skip;
        };
        if self.need_keyframe && !frame.keyframe {
            ledger.record_drop(Stage::Decoded);
            shared.request_keyframe();
            if self.control.is_some() && self.decoded_size.is_some() {
                self.waiting.get_or_insert((now, 0)).1 += 1;
            }
            return Step::Skip;
        }
        self.need_keyframe = false;
        let keyframe = frame.keyframe;
        let slice = EncodedSlice {
            frame_id: frame.frame_id,
            index: 0,
            count: 1,
            keyframe,
            data: frame.data,
        };
        let result = current.decode(std::slice::from_ref(&slice));
        shared.counters.record_decode(now.elapsed());
        match result {
            Ok(Some(image))
                if self.control.is_some() && resized(&mut self.decoded_size, &image) =>
            {
                debug!(
                    width = image.width,
                    height = image.height,
                    "the video size changed: reopening the decoder"
                );
                ledger.record_drop(Stage::Decoded);
                self.decoder = None;
                self.opened_format = None;
                self.need_keyframe = true;
                shared.request_keyframe();
                Step::Skip
            }
            Ok(Some(mut image)) => {
                self.health = DecodeHealth::default();
                if let Some((since, dropped)) = self.waiting.take() {
                    tracing::info!(
                        waited_ms = since.elapsed().as_millis() as u64,
                        dropped,
                        frame_id = image.frame_id,
                        "video decodable again after waiting for a keyframe"
                    );
                }
                ledger.mark(image.frame_id, Stage::Decoded, Instant::now());
                ledger.record_cpu_copies(Stage::Decoded, current.cpu_copies());
                bump(&shared.counters.decoded);
                if let Some(format) = self.opened_format {
                    image.color = format.color;
                }
                Step::Image(image)
            }
            Ok(None) => {
                ledger.record_drop(Stage::Decoded);
                self.health.failed(keyframe, false, now);
                if !keyframe
                    && self
                        .last_none_request
                        .is_none_or(|at| now.saturating_duration_since(at) >= DECODER_RETRY)
                {
                    shared.request_keyframe();
                    self.last_none_request = Some(now);
                }
                Step::Checked
            }
            Err(_) => {
                ledger.record_drop(Stage::Decoded);
                ledger.record_decode_error();
                current.reset();
                shared.request_keyframe();
                self.health.failed(keyframe, true, now);
                self.need_keyframe = self.control.is_some();
                Step::Checked
            }
        }
    }

    pub(super) fn fall_back(&mut self, now: Instant, shared: &Shared, ledger: &LatencyLedger) {
        let Some(control) = self.control else {
            return;
        };
        if !self.health.broken(now) {
            return;
        }
        let Some(failed) = self.decoder.take() else {
            return;
        };
        let (codec, backend) = (failed.codec(), failed.backend());
        drop(failed);
        let format = self.opened_format.unwrap_or(VideoFormat::SDR_420);
        self.health = DecodeHealth::default();
        self.need_keyframe = true;
        shared.request_keyframe();
        if !control.announces(codec, format) {
            self.opened_format = None;
            self.unavailable = control.wanted();
            control.give_up_codec(codec, false);
            return;
        }
        bump(&shared.counters.decoder_fallbacks);
        control.exclude(codec, backend);
        match control.open(codec, format) {
            Ok(next) => {
                warn!(
                    from = %decoder_label(codec, backend),
                    to = %decoder_label(codec, next.backend()),
                    "the decoder produces no image; switching"
                );
                set_decoder_label(ledger, codec, format, next.backend());
                self.decoder = Some(next);
            }
            Err(_) => {
                warn!(%codec, "no decoder of this codec produces an image; renegotiating without it");
                self.opened_format = None;
                self.unavailable = control.wanted();
                control.give_up_codec(codec, true);
            }
        }
    }
}
