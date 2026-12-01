use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_capture::CapturedFrame;
use coroom_codec::{Encoder, RawFrame};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use tracing::debug;

use super::channels::send_or_stop;
use super::encode_control::{BitrateGate, IDLE_KEYFRAME};
use super::{Compressed, EncodeControl, POLL, PipelineError, Shared, to_raw_frame};
use crate::latency::{LatencyLedger, Stage};
use crate::preview::PreviewWorker;

mod frame;
mod support;

use support::recycle;

type ScalePair = ((u32, u32), (u32, u32));

enum Next {
    Frame(Option<RawFrame>),
    Skip,
    Stop,
}

struct EncodeState {
    encoder: Option<Box<dyn Encoder>>,
    gate: BitrateGate,
    last: Option<RawFrame>,
    last_id: Option<u64>,
    last_at: Instant,
    preview: PreviewWorker,
    expected_len: usize,
    output_size: Option<(u32, u32)>,
    scaling: Option<ScalePair>,
    gpu_import_warned: bool,
}

pub(crate) fn encode_loop(
    encoder: Option<Box<dyn Encoder>>,
    rx: Receiver<CapturedFrame>,
    tx: Sender<Compressed>,
    shared: &Shared,
    ledger: &LatencyLedger,
    control: Option<&EncodeControl>,
) -> Result<(), PipelineError> {
    let mut state = EncodeState {
        encoder,
        gate: BitrateGate::default(),
        last: None,
        last_id: None,
        last_at: Instant::now(),
        preview: PreviewWorker::new(),
        expected_len: 0,
        output_size: None,
        scaling: None,
        gpu_import_warned: false,
    };
    while !shared.stopping() {
        state.reclaim(shared);
        let raw = match state.next_raw(&rx, shared, ledger) {
            Next::Frame(raw) => raw,
            Next::Skip => continue,
            Next::Stop => break,
        };
        let Some(compressed) = state.encode(raw, shared, ledger, control)? else {
            continue;
        };
        if send_or_stop(&tx, compressed, shared).is_err() {
            break;
        }
    }
    Ok(())
}

impl EncodeState {
    fn reclaim(&mut self, shared: &Shared) {
        for back in self.preview.returned() {
            if self.last.is_none() && self.last_id == Some(back.frame_id) {
                self.last = Some(back);
            } else {
                recycle(back);
            }
        }
        if !shared.sharing() {
            if let Some(old) = self.last.take() {
                recycle(old);
            }
            self.last_id = None;
        }
    }

    fn next_raw(
        &mut self,
        rx: &Receiver<CapturedFrame>,
        shared: &Shared,
        ledger: &LatencyLedger,
    ) -> Next {
        let mut frame = match rx.recv_timeout(POLL) {
            Ok(frame) => frame,
            Err(RecvTimeoutError::Timeout) => {
                if shared.sharing()
                    && shared.keyframe_requested.load(Ordering::Acquire)
                    && self.last_at.elapsed() >= IDLE_KEYFRAME
                {
                    self.last_at = Instant::now();
                    return Next::Frame(self.last.take());
                }
                return Next::Skip;
            }
            Err(RecvTimeoutError::Disconnected) => return Next::Stop,
        };
        while let Ok(newer) = rx.try_recv() {
            ledger.record_drop(Stage::Encoded);
            coroom_capture::pool::recycle_frame(std::mem::replace(&mut frame, newer));
        }
        self.last_at = Instant::now();
        let raw = to_raw_frame(frame);
        if raw.width == 0 || raw.height == 0 {
            ledger.record_drop(Stage::Encoded);
            recycle(raw);
            return Next::Skip;
        }
        if shared.note_captured_size((raw.width, raw.height)) {
            debug!(width = raw.width, height = raw.height, "capture size");
        }
        Next::Frame(Some(raw))
    }
}
