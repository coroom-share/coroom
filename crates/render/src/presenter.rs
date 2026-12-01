use std::fmt;
use std::sync::Arc;

use crate::{CursorImage, CursorOverlay, PresentFrame};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresentMode {
    Immediate,
    Mailbox,
    Fifo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    SurfaceLost,
    SurfaceRejected(String),
    Unsupported(String),
    Backend(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::SurfaceLost => f.write_str("the window surface was lost"),
            RenderError::SurfaceRejected(what) => {
                write!(f, "the GPU can no longer show the window: {what}")
            }
            RenderError::Unsupported(what) => write!(f, "unsupported graphics feature: {what}"),
            RenderError::Backend(what) => write!(f, "graphics backend error: {what}"),
        }
    }
}

impl std::error::Error for RenderError {}

pub trait Presenter: Send {
    fn present_mode(&self) -> PresentMode;

    fn resize(&mut self, width: u32, height: u32) -> Result<(), RenderError>;

    fn set_cursor(&mut self, cursor: CursorOverlay);

    fn set_cursor_image(&mut self, image: Option<Arc<CursorImage>>);

    fn present(&mut self, frame: &PresentFrame) -> Result<(), RenderError>;

    fn cpu_copies(&self) -> u32 {
        0
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct NullPresenter {
    presented: u64,
    last_frame_id: Option<u64>,
    cursor: Option<CursorOverlay>,
    cursor_image: Option<Arc<CursorImage>>,
    size: Option<(u32, u32)>,
}

impl NullPresenter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn presented(&self) -> u64 {
        self.presented
    }

    pub fn last_frame_id(&self) -> Option<u64> {
        self.last_frame_id
    }

    pub fn cursor(&self) -> Option<CursorOverlay> {
        self.cursor
    }

    pub fn cursor_image(&self) -> Option<&Arc<CursorImage>> {
        self.cursor_image.as_ref()
    }
}

impl Presenter for NullPresenter {
    fn present_mode(&self) -> PresentMode {
        PresentMode::Immediate
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), RenderError> {
        self.size = Some((width, height));
        Ok(())
    }

    fn set_cursor(&mut self, cursor: CursorOverlay) {
        self.cursor = Some(cursor);
    }

    fn set_cursor_image(&mut self, image: Option<Arc<CursorImage>>) {
        self.cursor_image = image;
    }

    fn present(&mut self, frame: &PresentFrame) -> Result<(), RenderError> {
        self.presented += 1;
        self.last_frame_id = Some(frame.frame_id);
        Ok(())
    }
}
