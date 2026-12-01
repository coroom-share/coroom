use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::SAMPLES_PER_CHANNEL;

#[derive(Debug, Clone, Default)]
pub struct Recording {
    pub channels: u16,
    pub samples: Vec<i16>,
    pub writes: Vec<(Instant, usize)>,
    pub underruns: u64,
}

impl Recording {
    pub fn frame_levels(&self) -> Vec<f32> {
        let frame = SAMPLES_PER_CHANNEL * usize::from(self.channels.max(1));
        self.samples
            .chunks_exact(frame)
            .map(crate::rms_dbfs)
            .collect()
    }

    pub fn longest_silence(&self, threshold_dbfs: f32, ignore_tail: bool) -> usize {
        let levels = self.frame_levels();
        let Some(start) = levels.iter().position(|level| *level > threshold_dbfs) else {
            return 0;
        };
        let end = if ignore_tail {
            levels
                .iter()
                .rposition(|level| *level > threshold_dbfs)
                .map_or(levels.len(), |i| i + 1)
        } else {
            levels.len()
        };
        let mut longest = 0;
        let mut run = 0;
        for level in &levels[start..end] {
            if *level > threshold_dbfs {
                run = 0;
            } else {
                run += 1;
                longest = longest.max(run);
            }
        }
        longest
    }
}

pub(super) fn lock(recording: &Mutex<Recording>) -> MutexGuard<'_, Recording> {
    recording.lock().unwrap_or_else(PoisonError::into_inner)
}
