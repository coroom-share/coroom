use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};

use coroom_capture::idle::IdleCapturer;
use coroom_capture::{CaptureError, CapturedFrame, Capturer};
use crossbeam_channel::{Receiver, Sender};
use tracing::debug;

use super::{POLL, PipelineError, Shared, send_latest};
use crate::latency::{LatencyLedger, Stage};
use crate::stats::bump;

pub(crate) fn capture_loop(
    mut capturer: Box<dyn Capturer>,
    tx: Sender<CapturedFrame>,
    evict: Receiver<CapturedFrame>,
    shared: &Shared,
    ledger: &LatencyLedger,
) -> Result<(), PipelineError> {
    shared.note_source(capturer.as_ref());
    let result = capture_frames(&mut capturer, &tx, &evict, shared, ledger);
    capturer.stop();
    if let Some(mut pending) = shared.next_capturer.take() {
        pending.stop();
    }
    result
}

fn apply_pending(capturer: &mut Box<dyn Capturer>, shared: &Shared) {
    if let Some(mut next) = shared.next_capturer.take() {
        capturer.stop();
        if let Some(options) = shared.latest_capture_options() {
            next.set_options(options);
        }
        if let Some(frames) = shared.latest_capture_gpu_frames() {
            next.set_gpu_frames(frames);
        }
        *capturer = next;
        shared.note_source(capturer.as_ref());
        shared.request_keyframe();
        debug!(sharing = shared.sharing(), "capture replaced");
    }
    if let Some(options) = shared.take_capture_options() {
        let applied = capturer.set_options(options);
        debug!(?applied, "live capture options");
    }
    if let Some(frames) = shared.take_capture_gpu_frames() {
        let applied = capturer.set_gpu_frames(frames);
        debug!(?applied, "live capture images");
    }
}

fn capture_frames(
    capturer: &mut Box<dyn Capturer>,
    tx: &Sender<CapturedFrame>,
    evict: &Receiver<CapturedFrame>,
    shared: &Shared,
    ledger: &LatencyLedger,
) -> Result<(), PipelineError> {
    while !shared.stopping() {
        apply_pending(capturer, shared);
        let polled = capturer.next_frame_timeout(POLL);
        if let Some(update) = capturer.take_cursor() {
            *shared.cursor.lock().unwrap_or_else(PoisonError::into_inner) = Some(update.cursor);
            if let Some(shape) = update.shape {
                shared.remember_shape(shape);
            }
        }
        let frame = match polled {
            Ok(Some(frame)) => frame,
            Ok(None) => continue,
            Err(CaptureError::TargetLost) if !capturer.shares_nothing() => {
                capturer.stop();
                *capturer = Box::new(IdleCapturer::new());
                shared.note_source(capturer.as_ref());
                shared.source_lost.store(true, Ordering::Release);
                debug!("the shared source is gone: continuing without sharing anything");
                continue;
            }
            Err(err) => return Err(PipelineError::Capture(err)),
        };
        ledger.mark(frame.frame_id, Stage::Captured, frame.captured_at);
        ledger.record_cpu_copies(Stage::Captured, frame.cpu_copies);
        bump(&shared.counters.captured);
        if let Some(cursor) = frame.cursor {
            *shared.cursor.lock().unwrap_or_else(PoisonError::into_inner) = Some(cursor);
        }
        if let Some(shape) = &frame.cursor_shape {
            shared.remember_shape(Arc::clone(shape));
        }
        if send_latest(tx, evict, frame, ledger, Stage::Encoded).is_err() {
            break;
        }
    }
    Ok(())
}
