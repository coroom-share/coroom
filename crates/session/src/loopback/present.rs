use std::sync::PoisonError;
use std::time::Instant;

use coroom_codec::RawFrame;
use crossbeam_channel::Receiver;

use super::channels::recv_latest;
use super::{DecodedFrame, FrameSink, PipelineError, Shared};
use crate::latency::{LatencyLedger, Stage};
use crate::stats::bump;

pub(crate) fn present_loop(
    mut sink: Box<dyn FrameSink>,
    rx: Receiver<RawFrame>,
    frames: Option<u64>,
    shared: &Shared,
    ledger: &LatencyLedger,
) -> Result<(), PipelineError> {
    shared.cursor_sink.set(sink.cursor_sink());
    let result = present_frames(sink.as_mut(), &rx, frames, shared, ledger);
    shared.cursor_sink.set(None);
    result
}

fn present_frames(
    sink: &mut dyn FrameSink,
    rx: &Receiver<RawFrame>,
    frames: Option<u64>,
    shared: &Shared,
    ledger: &LatencyLedger,
) -> Result<(), PipelineError> {
    let mut presented = 0u64;
    while let Some(frame) = recv_latest(rx, shared, ledger, Stage::Presented) {
        let frame_id = frame.frame_id;
        let cursor = *shared.cursor.lock().unwrap_or_else(PoisonError::into_inner);
        let cursor_shape = cursor.and_then(|cursor| shared.cursor_shape(cursor.shape_id));
        sink.present(DecodedFrame {
            frame,
            cursor,
            cursor_shape,
        })
        .map_err(PipelineError::Sink)?;
        if sink.shown() {
            ledger.mark(frame_id, Stage::Presented, Instant::now());
        } else {
            ledger.record_drop(Stage::Presented);
        }
        ledger.record_cpu_copies(Stage::Presented, sink.cpu_copies());
        bump(&shared.counters.presented);
        presented += 1;
        if frames.is_some_and(|limit| presented >= limit) {
            shared.finish(None);
            break;
        }
    }
    Ok(())
}
