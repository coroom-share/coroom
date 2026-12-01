use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use coroom_render::layer::VideoLayer;
use coroom_render::wgpu::VideoImporter;
use coroom_render::{CursorImage, CursorOverlay, PresentFrame, PresentImage};
use coroom_session::capture::{CursorShape, CursorState};
use coroom_session::loopback::{CursorSink, DecodedFrame, FrameSink, SinkError};
use iced_core::{Length, Rectangle, mouse};
use iced_wgpu::graphics::Viewport;
use iced_wgpu::primitive::{Pipeline, Primitive};
use iced_widget::shader;

use super::compose::Compositor;
use crate::probe::{to_cursor_image, to_present_frame};
use coroom_ui::Element;
use iced_wgpu::wgpu;

pub const SHOW_TIMEOUT: Duration = Duration::from_millis(100);

pub const CURSOR_PERIOD: Duration = Duration::from_millis(8);

static NEXT_FEED: AtomicU64 = AtomicU64::new(1);

static HDR_HEADROOM: AtomicU32 = AtomicU32::new(0x3f80_0000);

pub fn set_hdr_headroom(headroom: f32) {
    HDR_HEADROOM.store(headroom.max(1.0).to_bits(), Ordering::Relaxed);
}

pub(super) fn hdr_headroom() -> f32 {
    f32::from_bits(HDR_HEADROOM.load(Ordering::Relaxed))
}

pub type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub(crate) struct FeedState {
    frame: Option<PresentFrame>,
    cursor: Option<CursorOverlay>,
    cursor_image: Option<Arc<CursorImage>>,
    uploaded: Option<u64>,
    shown: Option<u64>,
    closed: bool,
    copies: u32,
    area: Option<[f32; 4]>,
}

pub struct VideoFeed {
    id: u64,
    state: Mutex<FeedState>,
    shown: Condvar,
    wake: Wake,
    importer: Option<VideoImporter>,
    compositor: Option<Weak<Compositor>>,
}

impl std::fmt::Debug for VideoFeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoFeed")
            .field("id", &self.id)
            .field("importer", &self.importer.is_some())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;

mod cursor;
pub use cursor::*;

mod sink;
pub use sink::*;

mod feed;
