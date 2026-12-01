use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::{IO_TIMEOUT, Shared};
use crate::{AudioError, AudioFormat, Played};

impl Shared {
    #[cfg_attr(not(all(target_os = "windows", feature = "wasapi")), allow(dead_code))]
    pub(crate) fn note_underrun(&self) {
        self.lock().underruns += 1;
    }

    pub(crate) fn pop_into(&self, out: &mut [i16]) {
        let mut ring = self.lock();
        if ring.samples.len() < out.len() && ring.last_push.is_some() {
            ring.underruns += 1;
        }
        for sample in out.iter_mut() {
            *sample = ring.samples.pop_front().unwrap_or(0);
        }
        drop(ring);
        self.cond.notify_all();
    }

    pub(crate) fn wait_ready(&self, format: AudioFormat) -> Result<(), AudioError> {
        let frame = format.samples_per_frame();
        let deadline = Instant::now() + IO_TIMEOUT;
        let mut ring = self.lock();
        loop {
            if let Some(err) = &ring.failure {
                return Err(err.clone());
            }
            if ring.samples.len() <= frame {
                return Ok(());
            }
            ring = self.wait(ring, deadline)?;
        }
    }

    pub(crate) fn write_frame(
        &self,
        format: AudioFormat,
        samples: &[i16],
        latency: Duration,
    ) -> Result<Played, AudioError> {
        let limit = (format.samples_per_frame() * 2).max(samples.len());
        let deadline = Instant::now() + IO_TIMEOUT;
        let mut ring = self.lock();
        loop {
            if let Some(err) = &ring.failure {
                return Err(err.clone());
            }
            if ring.samples.len() + samples.len() <= limit {
                break;
            }
            ring = self.wait(ring, deadline)?;
        }
        let queued = format.duration_of(ring.samples.len());
        let room = ring.capacity.saturating_sub(ring.samples.len());
        if samples.len() > room {
            ring.overruns += 1;
        }
        ring.samples.extend(samples.iter().take(room));
        ring.last_push = Some(Instant::now());
        drop(ring);
        let device = Duration::from_micros(self.delay_us.load(Ordering::Relaxed));
        let delay = if device.is_zero() { latency } else { device };
        Ok(Played {
            played_at_estimate: Instant::now() + queued + delay,
        })
    }
}
