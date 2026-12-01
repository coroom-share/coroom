use std::time::Duration;

use crate::{CaptureError, CaptureTarget, CapturedFrame, Capturer};

#[derive(Debug, Default)]
pub struct IdleCapturer;

impl IdleCapturer {
    pub fn new() -> Self {
        Self
    }
}

impl Capturer for IdleCapturer {
    fn targets(&self) -> Result<Vec<CaptureTarget>, CaptureError> {
        Ok(vec![CaptureTarget::Monitor {
            id: 0,
            name: "Nothing".to_owned(),
        }])
    }

    fn start(&mut self, _target: &CaptureTarget) -> Result<(), CaptureError> {
        Ok(())
    }

    fn next_frame(&mut self) -> Result<CapturedFrame, CaptureError> {
        Err(CaptureError::Unsupported(
            "nothing is shared: there are no frames".into(),
        ))
    }

    fn next_frame_timeout(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<CapturedFrame>, CaptureError> {
        std::thread::sleep(timeout);
        Ok(None)
    }

    fn stop(&mut self) {}

    fn shares_nothing(&self) -> bool {
        true
    }
}
