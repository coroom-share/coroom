use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

#[cfg(test)]
mod tests;
mod window;

pub(crate) use window::{LinkCounters, StatsWindow};

pub const STATS_PERIOD: Duration = Duration::from_secs(5);

const MAX_SAMPLES: usize = 4096;

const COUNTERS: usize = 14;

#[derive(Debug, Default)]
pub(crate) struct Counters {
    pub(crate) captured: AtomicU64,
    pub(crate) encoded: AtomicU64,
    pub(crate) encoded_bytes: AtomicU64,
    pub(crate) sent: AtomicU64,
    pub(crate) received: AtomicU64,
    pub(crate) received_bytes: AtomicU64,
    pub(crate) decoded: AtomicU64,
    pub(crate) presented: AtomicU64,
    pub(crate) forced_keyframes: AtomicU64,
    pub(crate) coalesced_requests: AtomicU64,
    pub(crate) keyframe_requests: AtomicU64,
    pub(crate) bitrate_changes: AtomicU64,
    pub(crate) decoder_fallbacks: AtomicU64,
    pub(crate) stalled_sends: AtomicU64,
    encode_us: Mutex<Vec<u32>>,
    decode_us: Mutex<Vec<u32>>,
    scale_us: Mutex<Vec<u32>>,
}

pub(crate) fn bump(counter: &AtomicU64) {
    counter.fetch_add(1, Ordering::Relaxed);
}

fn push_sample(samples: &Mutex<Vec<u32>>, took: Duration) {
    let mut samples = samples.lock().unwrap_or_else(PoisonError::into_inner);
    if samples.len() < MAX_SAMPLES {
        samples.push(u32::try_from(took.as_micros()).unwrap_or(u32::MAX));
    }
}

fn sample_count(samples: &Mutex<Vec<u32>>) -> usize {
    samples.lock().unwrap_or_else(PoisonError::into_inner).len()
}

fn take_percentiles(samples: &Mutex<Vec<u32>>) -> (f64, f64) {
    let mut samples = std::mem::take(&mut *samples.lock().unwrap_or_else(PoisonError::into_inner));
    samples.sort_unstable();
    let at = |p: f64| {
        if samples.is_empty() {
            0.0
        } else {
            let index = ((samples.len() - 1) as f64 * p).round() as usize;
            f64::from(samples[index]) / 1000.0
        }
    };
    (at(0.5), at(0.95))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VideoCounters {
    pub encoded: u64,
    pub forced_keyframes: u64,
    pub coalesced_requests: u64,
    pub received: u64,
    pub decoded: u64,
    pub keyframe_requests: u64,
    pub decoder_fallbacks: u64,
}

impl Counters {
    pub(crate) fn video(&self) -> VideoCounters {
        let load = |counter: &AtomicU64| counter.load(Ordering::Relaxed);
        VideoCounters {
            encoded: load(&self.encoded),
            forced_keyframes: load(&self.forced_keyframes),
            coalesced_requests: load(&self.coalesced_requests),
            received: load(&self.received),
            decoded: load(&self.decoded),
            keyframe_requests: load(&self.keyframe_requests),
            decoder_fallbacks: load(&self.decoder_fallbacks),
        }
    }

    pub(crate) fn record_encode(&self, took: Duration) {
        push_sample(&self.encode_us, took);
    }

    pub(crate) fn record_decode(&self, took: Duration) {
        push_sample(&self.decode_us, took);
    }

    pub(crate) fn record_scale(&self, took: Duration) {
        push_sample(&self.scale_us, took);
    }

    fn snapshot(&self) -> [u64; COUNTERS] {
        [
            &self.captured,
            &self.encoded,
            &self.encoded_bytes,
            &self.sent,
            &self.received,
            &self.received_bytes,
            &self.decoded,
            &self.presented,
            &self.forced_keyframes,
            &self.coalesced_requests,
            &self.keyframe_requests,
            &self.bitrate_changes,
            &self.decoder_fallbacks,
            &self.stalled_sends,
        ]
        .map(|counter| counter.load(Ordering::Relaxed))
    }
}
