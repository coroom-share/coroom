use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use super::frames::{Frames, Origin, survey};
use super::limits::MAX_SIDE;
use super::scale::SOFT;
use super::{Format, PictureError, Pixels, probe};

const SHORTEST_TICKS: u16 = 2;

const DEFAULT_DELAY: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub pixels: Pixels,
    pub delay: Duration,
}

pub struct Player {
    bytes: Shared,
    size: (u16, u16),
    max_side: u32,
    frames: Frames<Cursor<Shared>>,
}

#[derive(Clone)]
struct Shared(Arc<Vec<u8>>);

impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Player {
    pub fn open(bytes: Arc<Vec<u8>>, max_side: Option<u32>) -> Result<Self, PictureError> {
        let (Format::Gif, width, height) = probe(&bytes)? else {
            return Err(PictureError::Unsupported);
        };
        survey(&bytes, Origin::Received)?;
        let (bytes, size) = (Shared(bytes), (width, height));
        Ok(Self {
            frames: Frames::open(Cursor::new(bytes.clone()), Origin::Received, size)?,
            max_side: max_side.unwrap_or(MAX_SIDE).max(1),
            bytes,
            size,
        })
    }

    pub fn next_frame(&mut self) -> Result<Frame, PictureError> {
        let ticks = match self.frames.next()? {
            Some(ticks) => ticks,
            None => {
                let input = Cursor::new(self.bytes.clone());
                self.frames = Frames::open(input, Origin::Received, self.size)?;
                self.frames.next()?.ok_or(PictureError::Corrupt)?
            }
        };
        let shown = self.frames.canvas.raster();
        Ok(Frame {
            pixels: shown.within(u32::MAX, self.max_side, SOFT).into_pixels(),
            delay: if ticks < SHORTEST_TICKS {
                DEFAULT_DELAY
            } else {
                Duration::from_millis(u64::from(ticks) * 10)
            },
        })
    }
}
