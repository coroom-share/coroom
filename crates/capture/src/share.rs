use std::time::Duration;

use crate::{CaptureError, CaptureOptions, CapturedFrame, Capturer, GpuFrames};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureTarget {
    Monitor {
        id: u64,
        name: String,
    },
    Window {
        id: u64,
        title: String,
        app: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShareKind {
    #[default]
    Screen,
    App,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShareChoice {
    pub kind: ShareKind,
    pub target: Option<CaptureTarget>,
    pub restore_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickedShare {
    pub target: CaptureTarget,
    pub restore_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteControlDenied {
    Refused,
    Failed(String),
}

impl std::fmt::Display for RemoteControlDenied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RemoteControlDenied::Refused => f.write_str("remote control was refused"),
            RemoteControlDenied::Failed(why) => write!(f, "remote control is unavailable: {why}"),
        }
    }
}

pub type RestoreTokenSink = Box<dyn FnMut(Option<String>) + Send>;

struct Chosen {
    inner: Box<dyn Capturer>,
    target: CaptureTarget,
}

impl Capturer for Chosen {
    fn targets(&self) -> Result<Vec<CaptureTarget>, CaptureError> {
        Ok(vec![self.target.clone()])
    }

    fn start(&mut self, target: &CaptureTarget) -> Result<(), CaptureError> {
        self.inner.start(target)
    }

    fn next_frame(&mut self) -> Result<CapturedFrame, CaptureError> {
        self.inner.next_frame()
    }

    fn next_frame_timeout(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<CapturedFrame>, CaptureError> {
        self.inner.next_frame_timeout(timeout)
    }

    fn stop(&mut self) {
        self.inner.stop();
    }

    fn set_gpu_frames(&mut self, frames: GpuFrames) -> GpuFrames {
        self.inner.set_gpu_frames(frames)
    }

    fn set_options(&mut self, options: CaptureOptions) -> CaptureOptions {
        self.inner.set_options(options)
    }

    fn start_may_wait_for_user(&self) -> bool {
        self.inner.start_may_wait_for_user()
    }
}

#[cfg_attr(
    not(all(feature = "wgc", target_os = "windows")),
    expect(dead_code, reason = "only Windows offers targets in the UI")
)]
pub(crate) fn chosen(
    inner: Box<dyn Capturer>,
    target: Option<&CaptureTarget>,
) -> Box<dyn Capturer> {
    match target {
        Some(target) => Box::new(Chosen {
            inner,
            target: target.clone(),
        }),
        None => inner,
    }
}
