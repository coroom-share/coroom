use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use coroom_capture::GpuFrames;
use coroom_codec::{Encoder, RawFrame};
use tracing::warn;

use super::support::{Outcome, recycle, run};
use super::{BitrateGate, EncodeState};
use crate::latency::{LatencyLedger, Stage};
use crate::loopback::{Compressed, EncodeControl, PipelineError, Shared};
use crate::preview::PreviewTap;
use crate::stats::bump;

impl EncodeState {
    pub(super) fn encode(
        &mut self,
        raw: Option<RawFrame>,
        shared: &Shared,
        ledger: &LatencyLedger,
        control: Option<&EncodeControl>,
    ) -> Result<Option<Compressed>, PipelineError> {
        let tap = shared
            .preview
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(control) = control {
            if let Some(next) = control.take_next() {
                self.encoder = Some(next);
                self.gate = BitrateGate::default();
            }
            if !control.active.load(Ordering::Acquire) {
                self.stash(raw, tap.as_ref());
                return Ok(None);
            }
        }
        let Some(mut encoder) = self.encoder.take() else {
            self.stash(raw, tap.as_ref());
            return Ok(None);
        };
        let result = self.encode_with(encoder.as_mut(), raw, tap, shared, ledger, control);
        match (result, control) {
            (Err(err), Some(control)) => {
                control.fail(err.to_string());
                Ok(None)
            }
            (result, _) => {
                self.encoder = Some(encoder);
                result
            }
        }
    }

    fn encode_with(
        &mut self,
        encoder: &mut dyn Encoder,
        raw: Option<RawFrame>,
        tap: Option<Arc<PreviewTap>>,
        shared: &Shared,
        ledger: &LatencyLedger,
        control: Option<&EncodeControl>,
    ) -> Result<Option<Compressed>, PipelineError> {
        if let Some(control) = control {
            let target = control.bitrate_kbps.load(Ordering::Acquire);
            if let Some(kbps) = self
                .gate
                .decide(target, encoder.live_bitrate(), Instant::now())
            {
                match encoder.set_bitrate(kbps) {
                    Ok(()) => bump(&shared.counters.bitrate_changes),
                    Err(err) => {
                        warn!(kbps, error = %err, "the encoder does not accept that bitrate")
                    }
                }
            }
        }
        let forced = shared.take_keyframe_request();
        if forced {
            encoder.request_keyframe();
        }
        let started = Instant::now();
        let mut data = Vec::with_capacity(self.expected_len);
        let encoded = match run(encoder, raw.as_ref(), &mut data)? {
            Outcome::Encoded(encoded) => encoded,
            Outcome::Nothing => {
                if forced {
                    shared.request_keyframe();
                }
                return Ok(None);
            }
            Outcome::GpuImport(what) => {
                if !self.gpu_import_warned {
                    self.gpu_import_warned = true;
                    warn!(
                        encoder = %encoder.backend(),
                        error = %what,
                        "switching the capture to CPU memory: the encoder cannot read its images"
                    );
                }
                shared.set_capture_gpu_frames(GpuFrames::Off);
                ledger.record_drop(Stage::Encoded);
                if forced {
                    shared.request_keyframe();
                }
                if let Some(raw) = raw {
                    recycle(raw);
                }
                return Ok(None);
            }
        };
        if forced {
            bump(&shared.counters.forced_keyframes);
        }
        let encoded_at = Instant::now();
        shared.counters.record_encode(encoded_at - started);
        self.note_output_size(encoder, control, shared);
        let Some(frame_id) = raw
            .as_ref()
            .map(|raw| raw.frame_id)
            .or(encoded.map(|encoded| encoded.frame_id))
        else {
            ledger.record_drop(Stage::Encoded);
            return Ok(None);
        };
        self.stash(raw, tap.as_ref());
        ledger.record_cpu_copies(Stage::Encoded, encoder.cpu_copies());
        let Some(encoded) = encoded else {
            ledger.record_drop(Stage::Encoded);
            return Ok(None);
        };
        self.expected_len = data.len() + data.len() / 4;
        ledger.mark(frame_id, Stage::Encoded, encoded_at);
        if control.is_none() {
            ledger.mark(frame_id, Stage::Encrypted, encoded_at);
        }
        ledger.record_encoded_bytes_at(data.len() as u64, encoded_at);
        bump(&shared.counters.encoded);
        shared
            .counters
            .encoded_bytes
            .fetch_add(data.len() as u64, Ordering::Relaxed);
        Ok(Some(Compressed {
            frame_id,
            keyframe: encoded.keyframe,
            data,
        }))
    }
}
