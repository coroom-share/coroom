use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    PermissionDenied,
    TargetLost,
    Unsupported(String),
    Backend(String),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaptureError::PermissionDenied => f.write_str("capture permission denied"),
            CaptureError::TargetLost => f.write_str("the monitor or window no longer exists"),
            CaptureError::Unsupported(what) => write!(f, "capture not supported: {what}"),
            CaptureError::Backend(what) => write!(f, "capture backend error: {what}"),
        }
    }
}

impl std::error::Error for CaptureError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Backend {
    Synthetic,
    PipeWire,
    Wgc,
}

impl Backend {
    pub const fn name(self) -> &'static str {
        match self {
            Backend::Synthetic => "synthetic",
            Backend::PipeWire => "PipeWire (ScreenCast portal)",
            Backend::Wgc => "Windows.Graphics.Capture",
        }
    }
}
