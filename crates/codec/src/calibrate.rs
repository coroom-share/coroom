mod cache;
mod frames;
mod measure;
mod process;
#[cfg(test)]
mod tests;

use std::fmt;
use std::time::Duration;

use crate::Backend;

pub use cache::{CachedChoice, CalibrationCache, CalibrationKey, choice_from, resolution_class};
pub use frames::{hard_frame, synthetic_frame};
pub use measure::{calibrate, measure, pick, rank};
pub use process::adapter_identity;
pub(crate) use process::{forget_remembered, remember, remembered, remembered_all};

pub const FRAMES: u32 = 30;

pub const WARMUP: u32 = 5;

pub const OPEN_LIMIT: Duration = Duration::from_secs(1);

pub const ENCODE_BUDGET: Duration = Duration::from_millis(400);

pub const MIN_SAMPLES: usize = 8;

pub const PEAK_FRAMES: u64 = 6;

pub const PEAK_TOLERANCE: f64 = 1.1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationResult {
    pub backend: Backend,
    pub opened: bool,
    pub p50: Duration,
    pub p95: Duration,
    pub kbit_s: u32,
    pub samples: u32,
    pub peak_ratio_milli: u32,
    pub note: Option<String>,
}

impl CalibrationResult {
    pub fn peak_ratio(&self) -> f64 {
        f64::from(self.peak_ratio_milli) / 1000.0
    }

    pub fn fits(&self) -> bool {
        self.peak_ratio() <= PEAK_TOLERANCE
    }
}

impl fmt::Display for CalibrationResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.opened {
            return write!(
                f,
                "{}: dropped ({})",
                self.backend,
                self.note.as_deref().unwrap_or("did not open")
            );
        }
        write!(
            f,
            "{}: p50 {:.1} ms, p95 {:.1} ms, {} kbit/s ({} frames), largest frame {:.1}× the \
             interval{}",
            self.backend,
            self.p50.as_secs_f64() * 1000.0,
            self.p95.as_secs_f64() * 1000.0,
            self.kbit_s,
            self.samples,
            self.peak_ratio(),
            if self.fits() {
                ""
            } else {
                " (does not respect the ceiling)"
            }
        )
    }
}
