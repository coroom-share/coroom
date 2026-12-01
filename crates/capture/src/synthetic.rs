use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::CursorShape;

mod capture;
mod hdr;
mod pattern;
#[cfg(test)]
mod tests;

pub use coroom_proto::video::fit;
pub use hdr::HDR_BLOCK_SCRGB;
pub use pattern::{CURSOR_SHAPE_ID, CURSOR_SIDE, cursor_shape};

pub const TARGET_NAME: &str = "Synthetic";

#[derive(Debug)]
pub struct SyntheticCapturer {
    native: (u32, u32),
    width: u32,
    height: u32,
    period: Duration,
    band_rows: Vec<Vec<u8>>,
    white_row: Vec<u8>,
    black_row: Vec<u8>,
    next_tick: Option<Instant>,
    next_id: u64,
    render_cost: Duration,
    cursor_shape: Arc<CursorShape>,
    hdr: Option<Box<[u16; 256]>>,
}

impl SyntheticCapturer {
    pub fn new(width: u32, height: u32, fps: u32) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        Self {
            native: (width, height),
            width,
            height,
            period: Duration::from_secs(1) / fps.max(1),
            band_rows: pattern::band_rows(width),
            white_row: [255u8, 255, 255, 255].repeat(width as usize),
            black_row: [0u8, 0, 0, 255].repeat(width as usize),
            next_tick: None,
            next_id: 0,
            render_cost: Duration::ZERO,
            cursor_shape: Arc::new(cursor_shape()),
            hdr: None,
        }
    }

    fn set_size(&mut self, (width, height): (u32, u32)) {
        if (width, height) == (self.width, self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        self.band_rows = pattern::band_rows(width);
        self.white_row = [255u8, 255, 255, 255].repeat(width as usize);
        self.black_row = [0u8, 0, 0, 255].repeat(width as usize);
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn period(&self) -> Duration {
        self.period
    }
}
