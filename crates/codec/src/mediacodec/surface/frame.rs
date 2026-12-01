use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Release {
    Discard,
    Render,
    RenderAt(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentOutcome {
    Shown,
    Hidden,
    Discarded,
    Stale,
    Failed(String),
}

impl PresentOutcome {
    pub fn shown(&self) -> bool {
        matches!(self, PresentOutcome::Shown)
    }
}

pub(crate) trait OutputOwner: Send + Sync {
    fn release(&self, index: usize, generation: u64, how: Release) -> PresentOutcome;
}

pub struct SurfaceFrame {
    owner: Arc<dyn OutputOwner>,
    index: usize,
    generation: u64,
    released: AtomicBool,
    width: u32,
    height: u32,
    pts_us: u64,
    decoded_at: Instant,
}

impl SurfaceFrame {
    pub(crate) fn new(
        owner: Arc<dyn OutputOwner>,
        index: usize,
        generation: u64,
        (width, height): (u32, u32),
        pts_us: u64,
        decoded_at: Instant,
    ) -> Self {
        Self {
            owner,
            index,
            generation,
            released: AtomicBool::new(false),
            width,
            height,
            pts_us,
            decoded_at,
        }
    }

    pub fn present(&self) -> PresentOutcome {
        self.release(Release::Render)
    }

    pub fn present_at(&self, monotonic_ns: i64) -> PresentOutcome {
        self.release(Release::RenderAt(monotonic_ns))
    }

    pub fn discard(&self) -> PresentOutcome {
        self.release(Release::Discard)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn pts_us(&self) -> u64 {
        self.pts_us
    }

    pub fn decoded_at(&self) -> Instant {
        self.decoded_at
    }

    pub fn is_released(&self) -> bool {
        self.released.load(Ordering::Acquire)
    }

    fn release(&self, how: Release) -> PresentOutcome {
        if self.released.swap(true, Ordering::AcqRel) {
            return PresentOutcome::Stale;
        }
        self.owner.release(self.index, self.generation, how)
    }
}

impl Drop for SurfaceFrame {
    fn drop(&mut self) {
        if !self.released.swap(true, Ordering::AcqRel) {
            let _ = self
                .owner
                .release(self.index, self.generation, Release::Discard);
        }
    }
}

impl fmt::Debug for SurfaceFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SurfaceFrame")
            .field("index", &self.index)
            .field("generation", &self.generation)
            .field("size", &(self.width, self.height))
            .field("pts_us", &self.pts_us)
            .field("released", &self.is_released())
            .finish_non_exhaustive()
    }
}
