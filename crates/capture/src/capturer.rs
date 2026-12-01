use std::time::Duration;

use crate::{CaptureError, CaptureOptions, CaptureTarget, CapturedFrame, CursorUpdate, GpuFrames};

pub trait Capturer: Send {
    fn targets(&self) -> Result<Vec<CaptureTarget>, CaptureError>;

    fn start(&mut self, target: &CaptureTarget) -> Result<(), CaptureError>;

    fn next_frame(&mut self) -> Result<CapturedFrame, CaptureError>;

    fn next_frame_timeout(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<CapturedFrame>, CaptureError> {
        let _ = timeout;
        self.next_frame().map(Some)
    }

    fn stop(&mut self);

    fn set_gpu_frames(&mut self, frames: GpuFrames) -> GpuFrames {
        let _ = frames;
        GpuFrames::Off
    }

    fn set_options(&mut self, options: CaptureOptions) -> CaptureOptions {
        CaptureOptions {
            hdr: false,
            ..options
        }
    }

    fn start_may_wait_for_user(&self) -> bool {
        false
    }

    fn shares_nothing(&self) -> bool {
        false
    }

    fn take_cursor(&mut self) -> Option<CursorUpdate> {
        None
    }
}
