use std::time::Instant;

use super::{MAX_CAPTURE_FRAMES, Ring, SILENCE_AFTER, Shared};
use crate::{AudioError, AudioFormat, Captured};

impl Shared {
    pub(crate) fn has_frame(&self, format: AudioFormat) -> bool {
        let ring = self.lock();
        ring.failure.is_none() && ring.samples.len() >= format.samples_per_frame()
    }

    pub(crate) fn push(
        &self,
        format: AudioFormat,
        samples: impl ExactSizeIterator<Item = i16>,
        captured_at: Option<Instant>,
    ) {
        let len = samples.len();
        let end = match captured_at {
            Some(first) => first + format.duration_of(len),
            None => Instant::now(),
        };
        let mut ring = self.lock();
        for sample in samples {
            if ring.samples.len() >= ring.capacity {
                ring.samples.pop_front();
                ring.overruns += 1;
            }
            ring.samples.push_back(sample);
        }
        ring.last_push = Some(end);
        ring.last_chunk = len;
        drop(ring);
        self.cond.notify_all();
        if let Some(arrivals) = self.arrivals.get() {
            arrivals.notify();
        }
    }

    #[cfg_attr(not(all(target_os = "windows", feature = "wasapi")), allow(dead_code))]
    pub(crate) fn push_gap(&self, format: AudioFormat, frames: u64) {
        let mut ring = self.lock();
        let samples = usize::try_from(frames)
            .unwrap_or(usize::MAX)
            .saturating_mul(usize::from(format.channels.max(1)))
            .min(ring.capacity);
        for _ in 0..samples {
            if ring.samples.len() >= ring.capacity {
                ring.samples.pop_front();
                ring.overruns += 1;
            }
            ring.samples.push_back(0);
        }
    }

    pub(super) fn head_captured_at(ring: &Ring, format: AudioFormat) -> Option<Instant> {
        let last = ring.last_push?;
        Some(
            last.checked_sub(format.duration_of(ring.samples.len()))
                .unwrap_or(last),
        )
    }

    pub(crate) fn read_frame(
        &self,
        format: AudioFormat,
        out: &mut Vec<i16>,
    ) -> Result<Captured, AudioError> {
        let needed = format.samples_per_frame();
        let deadline = Instant::now() + SILENCE_AFTER;
        let mut ring = self.lock();
        loop {
            if let Some(err) = &ring.failure {
                return Err(err.clone());
            }
            if ring.samples.len() >= needed {
                break;
            }
            match self.wait(ring, deadline) {
                Ok(guard) => ring = guard,
                Err(_) => {
                    let mut ring = self.lock();
                    ring.underruns += 1;
                    drop(ring);
                    out.clear();
                    out.resize(needed, 0);
                    return Ok(Captured {
                        samples: needed,
                        captured_at: Instant::now(),
                        channels: format.channels,
                    });
                }
            }
        }
        let excess = ring
            .samples
            .len()
            .saturating_sub(needed * MAX_CAPTURE_FRAMES);
        if excess > 0 {
            let drop_to = excess + needed * (MAX_CAPTURE_FRAMES - 2);
            let keep = ring.samples.len() - needed;
            ring.samples.drain(..drop_to.min(keep));
            ring.overruns += 1;
        }
        let captured_at = Self::head_captured_at(&ring, format).unwrap_or_else(Instant::now);
        out.clear();
        out.extend(ring.samples.drain(..needed));
        Ok(Captured {
            samples: needed,
            captured_at,
            channels: format.channels,
        })
    }

    pub(crate) fn try_take(&self, format: AudioFormat, out: &mut Vec<i16>) -> Option<Instant> {
        let needed = format.samples_per_frame();
        let mut ring = self.lock();
        if ring.failure.is_some() || ring.samples.len() < needed {
            return None;
        }
        let keep = needed + needed.max(ring.last_chunk);
        let excess = ring.samples.len().saturating_sub(keep);
        if excess > 0 {
            ring.samples.drain(..excess);
            ring.overruns += 1;
        }
        let captured_at = Self::head_captured_at(&ring, format);
        out.clear();
        out.extend(ring.samples.drain(..needed));
        captured_at
    }

    pub(crate) fn backlog_full(&self, format: AudioFormat) -> bool {
        let needed = format.samples_per_frame();
        let ring = self.lock();
        ring.failure.is_none() && ring.samples.len() >= needed + needed.max(ring.last_chunk)
    }
}
