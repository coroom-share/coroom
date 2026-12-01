use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use coroom_capture::{CaptureOptions, CursorShape, CursorState, GpuFrames};

use super::{CURSOR_SHAPES, PipelineError};
use crate::preview::PreviewTap;
use crate::stats::Counters;

mod capture;
mod slots;

pub(crate) use slots::CapturerSlot;
pub(super) use slots::CursorSinkSlot;

#[derive(Debug, Default)]
pub(crate) struct Shared {
    pub(crate) stop: AtomicBool,
    pub(crate) keyframe_requested: AtomicBool,
    pub(crate) cursor: Mutex<Option<CursorState>>,
    cursor_shapes: Mutex<VecDeque<Arc<CursorShape>>>,
    finished: Mutex<bool>,
    finished_changed: Condvar,
    failure: Mutex<Option<PipelineError>>,
    pub(crate) preview: Mutex<Option<Arc<PreviewTap>>>,
    pub(crate) counters: Counters,
    pub(crate) next_capturer: CapturerSlot,
    capture_options: Mutex<Option<CaptureOptions>>,
    capture_options_pending: AtomicBool,
    capture_gpu_frames: Mutex<Option<GpuFrames>>,
    capture_gpu_frames_pending: AtomicBool,
    captured_size: Mutex<Option<(u32, u32)>>,
    pub(super) cursor_sink: CursorSinkSlot,
    nothing_shared: AtomicBool,
    pub(super) source_lost: AtomicBool,
}

impl Shared {
    pub(crate) fn stopping(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    pub(crate) fn finish(&self, error: Option<PipelineError>) {
        if let Some(error) = error {
            let mut failure = self.failure.lock().unwrap_or_else(PoisonError::into_inner);
            failure.get_or_insert(error);
        }
        self.stop.store(true, Ordering::Release);
        *self.finished.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.finished_changed.notify_all();
    }

    pub(crate) fn remember_shape(&self, shape: Arc<CursorShape>) -> bool {
        let mut shapes = self
            .cursor_shapes
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = shapes.iter().position(|s| s.shape_id == shape.shape_id) {
            if Arc::ptr_eq(&shapes[at], &shape) || *shapes[at] == *shape {
                return false;
            }
            shapes.remove(at);
        }
        shapes.push_back(shape);
        while shapes.len() > CURSOR_SHAPES {
            shapes.pop_front();
        }
        true
    }

    pub(crate) fn set_cursor(&self, cursor: CursorState) {
        *self.cursor.lock().unwrap_or_else(PoisonError::into_inner) = Some(cursor);
        if let Some(sink) = self.cursor_sink.get() {
            sink.cursor_moved(cursor, self.cursor_shape(cursor.shape_id));
        }
    }

    pub(crate) fn cursor_shape(&self, shape_id: u64) -> Option<Arc<CursorShape>> {
        self.cursor_shapes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .rev()
            .find(|shape| shape.shape_id == shape_id)
            .cloned()
    }

    pub(crate) fn request_keyframe(&self) {
        self.keyframe_requested.store(true, Ordering::Release);
    }

    pub(crate) fn take_keyframe_request(&self) -> bool {
        self.keyframe_requested.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn is_finished(&self) -> bool {
        *self.finished.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn wait(&self, timeout: Duration) -> bool {
        let finished = self.finished.lock().unwrap_or_else(PoisonError::into_inner);
        let (finished, _) = self
            .finished_changed
            .wait_timeout_while(finished, timeout, |finished| !*finished)
            .unwrap_or_else(PoisonError::into_inner);
        *finished
    }

    pub(crate) fn failure(&self) -> Option<PipelineError> {
        self.failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
