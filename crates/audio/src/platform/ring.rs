use std::collections::VecDeque;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use crate::{AudioError, AudioFormat, DeviceCounters};

mod arrivals;
mod capture;
mod playback;
mod pull;

#[cfg(test)]
mod tests;

pub(crate) use arrivals::Arrivals;
pub(crate) use pull::Pull;

const RING_MS: usize = 500;

pub(crate) const IO_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) const SILENCE_AFTER: Duration = Duration::from_millis(40);

const MAX_CAPTURE_FRAMES: usize = 3;

#[derive(Debug)]
pub(crate) struct Ring {
    pub(crate) samples: VecDeque<i16>,
    pub(crate) capacity: usize,
    pub(crate) last_push: Option<Instant>,
    pub(crate) last_chunk: usize,
    pub(crate) failure: Option<AudioError>,
    pub(crate) overruns: u64,
    pub(crate) underruns: u64,
}

#[derive(Debug)]
pub(crate) struct Shared {
    ring: Mutex<Ring>,
    pub(crate) cond: Condvar,
    pub(crate) delay_us: AtomicU64,
    arrivals: OnceLock<Arc<Arrivals>>,
}

impl Shared {
    pub(crate) fn new(format: AudioFormat) -> Arc<Self> {
        let capacity = format.samples_per_frame() * RING_MS / crate::FRAME_DURATION_MS as usize;
        Arc::new(Self {
            ring: Mutex::new(Ring {
                samples: VecDeque::with_capacity(capacity),
                capacity,
                last_push: None,
                last_chunk: 0,
                failure: None,
                overruns: 0,
                underruns: 0,
            }),
            cond: Condvar::new(),
            delay_us: AtomicU64::new(0),
            arrivals: OnceLock::new(),
        })
    }

    pub(crate) fn notify_arrivals_to(&self, arrivals: Arc<Arrivals>) {
        let _ = self.arrivals.set(arrivals);
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Ring> {
        self.ring.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn counters(&self) -> DeviceCounters {
        let ring = self.lock();
        DeviceCounters {
            underruns: ring.underruns,
            overruns: ring.overruns,
        }
    }

    pub(crate) fn failure(&self) -> Option<AudioError> {
        self.lock().failure.clone()
    }

    pub(crate) fn fail(&self, err: AudioError) {
        let mut ring = self.lock();
        if ring.failure.is_none() {
            ring.failure = Some(err);
        }
        drop(ring);
        self.cond.notify_all();
    }

    pub(super) fn wait<'a>(
        &self,
        ring: MutexGuard<'a, Ring>,
        deadline: Instant,
    ) -> Result<MutexGuard<'a, Ring>, AudioError> {
        let now = Instant::now();
        if now >= deadline {
            return Err(AudioError::DeviceLost);
        }
        Ok(self
            .cond
            .wait_timeout(ring, deadline - now)
            .map(|(guard, _)| guard)
            .unwrap_or_else(|poisoned| poisoned.into_inner().0))
    }
}
