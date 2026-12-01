use std::time::Instant;

use super::{BUCKET_EXTRA_KBPS, BUCKET_HEADROOM};

#[derive(Debug)]
pub(super) struct Bucket {
    rate: f64,
    burst: f64,
    tokens: f64,
    last: Instant,
}

impl Bucket {
    pub(super) fn new(kbps: u32) -> Self {
        let rate = (f64::from(kbps) * BUCKET_HEADROOM + BUCKET_EXTRA_KBPS) * 125.0;
        let burst = (rate / 2.0).max(65_536.0);
        Self {
            rate,
            burst,
            tokens: burst,
            last: Instant::now(),
        }
    }

    pub(super) fn allow(&mut self, bytes: usize, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.last).as_secs_f64();
        self.last = now;
        self.tokens = (self.tokens + elapsed * self.rate).min(self.burst);
        let bytes = bytes as f64;
        if self.tokens >= bytes {
            self.tokens -= bytes;
            true
        } else {
            false
        }
    }
}
