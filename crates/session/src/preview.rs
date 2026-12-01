use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use coroom_codec::convert::bgra_to_i420;
use coroom_codec::{PixelFormat, RawFrame};

mod downscale;
#[cfg(test)]
mod tests;
mod worker;

pub use downscale::downscale_bgra;
pub(crate) use worker::PreviewWorker;

pub const PREVIEW_PERIOD: Duration = Duration::from_millis(500);

pub const PREVIEW_WIDTH: u32 = 480;

pub type PreviewCallback = Box<dyn Fn(Option<RawFrame>) + Send + Sync>;

pub struct PreviewTap {
    period: Duration,
    max_width: u32,
    callback: PreviewCallback,
    state: Mutex<TapState>,
    enabled: AtomicBool,
}

#[derive(Default)]
struct TapState {
    last: Option<Instant>,
    gpu_reported: bool,
}

impl std::fmt::Debug for PreviewTap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewTap")
            .field("period", &self.period)
            .field("max_width", &self.max_width)
            .finish_non_exhaustive()
    }
}

impl PreviewTap {
    pub fn new(callback: PreviewCallback) -> Self {
        Self::with(PREVIEW_PERIOD, PREVIEW_WIDTH, callback)
    }

    pub fn with(period: Duration, max_width: u32, callback: PreviewCallback) -> Self {
        Self {
            period,
            max_width: max_width.max(2),
            callback,
            state: Mutex::new(TapState::default()),
            enabled: AtomicBool::new(true),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn period(&self) -> Duration {
        self.period
    }

    pub fn max_width(&self) -> u32 {
        self.max_width
    }

    pub fn wants(&self, frame: &RawFrame) -> bool {
        if !self.is_enabled() {
            return false;
        }
        let now = Instant::now();
        let gpu = frame.gpu.is_some();
        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state
                .last
                .is_some_and(|last| now.duration_since(last) < self.period)
            {
                return false;
            }
            state.last = Some(now);
            if gpu && std::mem::replace(&mut state.gpu_reported, true) {
                return false;
            }
            state.gpu_reported = gpu;
        }
        if gpu {
            (self.callback)(None);
            return false;
        }
        frame.format == PixelFormat::Bgra
    }

    pub fn render(&self, frame: &RawFrame) {
        if frame.format != PixelFormat::Bgra || frame.gpu.is_some() {
            return;
        }
        if let Some(small) = downscale_bgra(
            &frame.data,
            frame.stride,
            (frame.width, frame.height),
            self.max_width,
            frame.frame_id,
        ) && let Ok(i420) = bgra_to_i420(&small)
        {
            (self.callback)(Some(i420));
        }
    }
}
