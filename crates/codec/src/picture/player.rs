use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::canvas::Canvas;
use super::film::Film;
use super::limits::MAX_SIDE;
use super::scale::SOFT;
use super::{Format, PictureError, Pixels, probe};

const SHORTEST_TICKS: u16 = 2;

const DEFAULT_DELAY: Duration = Duration::from_millis(100);

const PIXELS_PER_SECOND: u64 = 24 * 1024 * 1024;

const TIMES_ITS_COST: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub pixels: Pixels,
    pub delay: Duration,
}

pub struct Player {
    bytes: Arc<Vec<u8>>,
    film: Film,
    canvas: Canvas,
    next: usize,
    max_side: u32,
    failed: Option<PictureError>,
}

impl fmt::Debug for Player {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Player")
            .field("size", &(self.film.width, self.film.height))
            .field("max_side", &self.max_side)
            .finish_non_exhaustive()
    }
}

impl Player {
    pub fn open(bytes: Arc<Vec<u8>>, max_side: Option<u32>) -> Result<Self, PictureError> {
        let (Format::Gif, width, height) = probe(&bytes)? else {
            return Err(PictureError::Unsupported);
        };
        let film = Film::open(&bytes)?;
        Ok(Self {
            canvas: Canvas::new(width, height),
            next: film.first,
            max_side: max_side.unwrap_or(MAX_SIDE).max(1),
            failed: None,
            film,
            bytes,
        })
    }

    pub fn next_frame(&mut self) -> Result<Frame, PictureError> {
        if let Some(error) = self.failed {
            return Err(error);
        }
        let start = Instant::now();
        let ticks = self
            .advance()
            .inspect_err(|&error| self.failed = Some(error))?;
        let shown = self.canvas.raster();
        Ok(Frame {
            pixels: shown.within(u32::MAX, self.max_side, SOFT).into_pixels(),
            delay: delay(ticks, self.canvas.pixels(), start.elapsed()),
        })
    }

    fn advance(&mut self) -> Result<u16, PictureError> {
        let mut shown = self.film.show(&self.bytes, self.next, &mut self.canvas)?;
        if shown.is_none() {
            self.canvas.clear();
            shown = self
                .film
                .show(&self.bytes, self.film.first, &mut self.canvas)?;
        }
        let (ticks, next) = shown.ok_or(PictureError::Corrupt)?;
        self.next = next;
        Ok(ticks)
    }
}

pub(super) fn delay(ticks: u16, pixels: usize, cost: Duration) -> Duration {
    let asked = if ticks < SHORTEST_TICKS {
        DEFAULT_DELAY
    } else {
        Duration::from_millis(u64::from(ticks) * 10)
    };
    let least = pixels as u64 * 1_000_000 / PIXELS_PER_SECOND;
    asked
        .max(Duration::from_micros(least))
        .max(cost * TIMES_ITS_COST)
}
