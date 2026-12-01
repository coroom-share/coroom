use std::any::Any;
use std::sync::Arc;
use std::time::Instant;

use crate::{CursorShape, CursorState};

mod gpu;

#[cfg(windows)]
pub use gpu::D3D11Frame;
#[cfg(unix)]
pub use gpu::{DmaBufFrame, DmaBufPlane};

pub type Release = Arc<dyn Any + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FramePixels {
    Bgra {
        data: Vec<u8>,
        stride: u32,
    },
    Rgba16F {
        data: Vec<u8>,
        stride: u32,
    },
    #[cfg(unix)]
    DmaBuf(Arc<DmaBufFrame>),
    #[cfg(windows)]
    D3D11(Arc<D3D11Frame>),
}

impl FramePixels {
    pub fn is_gpu(&self) -> bool {
        !matches!(self, FramePixels::Bgra { .. } | FramePixels::Rgba16F { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureOptions {
    pub max_fps: u32,
    pub hdr: bool,
    pub max_size: Option<(u32, u32)>,
}

impl Default for CaptureOptions {
    fn default() -> Self {
        Self {
            max_fps: 60,
            hdr: false,
            max_size: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GpuFrames {
    #[default]
    Off,
    DmaBuf {
        modifiers: Vec<u64>,
    },
    D3D11,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedFrame {
    pub frame_id: u64,
    pub width: u32,
    pub height: u32,
    pub captured_at: Instant,
    pub cursor: Option<CursorState>,
    pub cursor_shape: Option<Arc<CursorShape>>,
    pub pixels: FramePixels,
    pub cpu_copies: u32,
}
