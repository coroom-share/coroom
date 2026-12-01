use std::sync::PoisonError;
use std::sync::atomic::Ordering;

use coroom_capture::{CaptureOptions, Capturer, GpuFrames};

use super::Shared;

impl Shared {
    pub(crate) fn sharing(&self) -> bool {
        !self.nothing_shared.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub(crate) fn set_sharing(&self, sharing: bool) {
        self.nothing_shared.store(!sharing, Ordering::Release);
    }

    pub(crate) fn take_source_lost(&self) -> bool {
        self.source_lost.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn note_source(&self, capturer: &dyn Capturer) {
        self.nothing_shared
            .store(capturer.shares_nothing(), Ordering::Release);
    }

    pub(crate) fn set_capture_options(&self, options: CaptureOptions) {
        *self
            .capture_options
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(options);
        self.capture_options_pending.store(true, Ordering::Release);
    }

    pub(crate) fn take_capture_options(&self) -> Option<CaptureOptions> {
        if !self.capture_options_pending.swap(false, Ordering::AcqRel) {
            return None;
        }
        self.latest_capture_options()
    }

    pub(crate) fn latest_capture_options(&self) -> Option<CaptureOptions> {
        *self
            .capture_options
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set_capture_gpu_frames(&self, frames: GpuFrames) {
        *self
            .capture_gpu_frames
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(frames);
        self.capture_gpu_frames_pending
            .store(true, Ordering::Release);
    }

    pub(crate) fn take_capture_gpu_frames(&self) -> Option<GpuFrames> {
        if !self
            .capture_gpu_frames_pending
            .swap(false, Ordering::AcqRel)
        {
            return None;
        }
        self.latest_capture_gpu_frames()
    }

    pub(crate) fn latest_capture_gpu_frames(&self) -> Option<GpuFrames> {
        self.capture_gpu_frames
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn note_captured_size(&self, size: (u32, u32)) -> bool {
        let mut known = self
            .captured_size
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *known == Some(size) {
            return false;
        }
        *known = Some(size);
        true
    }

    pub(crate) fn captured_size(&self) -> Option<(u32, u32)> {
        *self
            .captured_size
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
