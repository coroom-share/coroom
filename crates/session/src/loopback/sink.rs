use std::fmt;
use std::sync::Arc;

use coroom_capture::{CaptureError, CursorShape, CursorState};
use coroom_codec::CodecError;

use super::DecodedFrame;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinkError(pub String);

impl fmt::Display for SinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SinkError {}

pub trait FrameSink: Send {
    fn present(&mut self, frame: DecodedFrame) -> Result<(), SinkError>;

    fn cpu_copies(&self) -> u32 {
        0
    }

    fn shown(&self) -> bool {
        true
    }

    fn cursor_sink(&self) -> Option<Arc<dyn CursorSink>> {
        None
    }
}

pub trait CursorSink: Send + Sync {
    fn cursor_moved(&self, cursor: CursorState, shape: Option<Arc<CursorShape>>);
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NullSink;

impl FrameSink for NullSink {
    fn present(&mut self, _frame: DecodedFrame) -> Result<(), SinkError> {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineError {
    Capture(CaptureError),
    Codec(CodecError),
    Transport(String),
    Sink(SinkError),
    Thread(String),
}

impl fmt::Display for PipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PipelineError::Capture(err) => write!(f, "capture: {err}"),
            PipelineError::Codec(err) => write!(f, "codec: {err}"),
            PipelineError::Transport(err) => write!(f, "transport: {err}"),
            PipelineError::Sink(err) => write!(f, "presentation: {err}"),
            PipelineError::Thread(err) => write!(f, "pipeline thread: {err}"),
        }
    }
}

impl std::error::Error for PipelineError {}
