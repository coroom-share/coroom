use std::time::{Duration, Instant};

pub const BULK_START_KBPS: u32 = 1_000;

pub const BULK_FLOOR_KBPS: u32 = 100;

pub const BULK_CEILING_KBPS: u32 = 20_000;

pub const BULK_STEP: Duration = Duration::from_millis(100);

pub const BULK_GROWTH: f64 = 1.25;

pub const BULK_BACKOFF: f64 = 0.6;

pub const BULK_RTT_MARGIN: Duration = Duration::from_millis(10);

pub const BULK_BASE_WINDOW: Duration = Duration::from_secs(5);

pub const BULK_BURST: Duration = Duration::from_millis(20);

pub const BULK_IDLE: Duration = Duration::from_secs(1);

pub const BULK_BUSY_SHARE: f64 = 0.5;

pub const BULK_MIN_CHUNK: usize = 1200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathSample {
    pub rtt: Duration,
    pub lost_packets: u64,
}

#[derive(Debug, Clone)]
pub struct BulkPacer {
    rate_kbps: f64,
    ceiling_kbps: u32,
    credit: f64,
    refilled: Instant,
    granted: usize,
    stepped: Option<Instant>,
    lost: Option<u64>,
    pressed: bool,
    base: [Option<Duration>; 2],
    base_rotated: Instant,
}

impl BulkPacer {
    pub fn new(now: Instant) -> Self {
        Self {
            rate_kbps: f64::from(BULK_START_KBPS),
            ceiling_kbps: BULK_CEILING_KBPS,
            credit: 0.0,
            refilled: now,
            granted: 0,
            stepped: None,
            lost: None,
            pressed: false,
            base: [None; 2],
            base_rotated: now,
        }
    }

    pub fn rate_kbps(&self) -> u32 {
        self.rate_kbps.round() as u32
    }

    pub fn ceiling_kbps(&self) -> u32 {
        self.ceiling_kbps
    }

    pub fn floor_kbps(&self) -> u32 {
        BULK_FLOOR_KBPS.min(self.ceiling_kbps)
    }

    pub fn set_ceiling_kbps(&mut self, kbps: u32) {
        self.ceiling_kbps = kbps.max(1);
        self.clamp();
    }

    pub fn set_pressed(&mut self, pressed: bool) {
        self.pressed = pressed;
    }

    fn clamp(&mut self) {
        self.rate_kbps = self
            .rate_kbps
            .clamp(f64::from(self.floor_kbps()), f64::from(self.ceiling_kbps));
    }

    fn bytes_per_second(&self) -> f64 {
        self.rate_kbps * 125.0
    }

    fn burst(&self) -> f64 {
        (self.bytes_per_second() * BULK_BURST.as_secs_f64()).max(BULK_MIN_CHUNK as f64)
    }

    pub fn base_rtt(&self) -> Option<Duration> {
        self.base.iter().flatten().min().copied()
    }

    fn track_base(&mut self, now: Instant, rtt: Duration) {
        if now.saturating_duration_since(self.base_rotated) >= BULK_BASE_WINDOW {
            self.base = [None, self.base[0]];
            self.base_rotated = now;
        }
        self.base[0] = Some(self.base[0].map_or(rtt, |base| base.min(rtt)));
    }

    fn rest(&mut self) {
        self.rate_kbps = self.rate_kbps.min(f64::from(BULK_START_KBPS));
        self.clamp();
        self.granted = 0;
        self.stepped = None;
        self.lost = None;
    }

    pub fn observe(&mut self, now: Instant, sample: PathSample) {
        self.track_base(now, sample.rtt);
        if now.saturating_duration_since(self.refilled) >= BULK_IDLE {
            self.rest();
        }
        let Some(stepped) = self.stepped else {
            self.stepped = Some(now);
            self.lost = Some(sample.lost_packets);
            return;
        };
        let elapsed = now.saturating_duration_since(stepped);
        if elapsed < BULK_STEP {
            return;
        }
        self.stepped = Some(now);
        let lost = self.lost.is_some_and(|seen| sample.lost_packets > seen);
        self.lost = Some(sample.lost_packets);
        let base = self.base_rtt().unwrap_or(sample.rtt);
        let delayed = sample.rtt > base + BULK_RTT_MARGIN;
        let allowed = self.bytes_per_second() * elapsed.as_secs_f64();
        let busy = self.granted as f64 >= allowed * BULK_BUSY_SHARE;
        self.granted = 0;
        if lost || delayed || self.pressed {
            self.rate_kbps *= BULK_BACKOFF;
        } else if busy {
            self.rate_kbps *= BULK_GROWTH;
        }
        self.clamp();
    }

    fn refill(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.refilled).as_secs_f64();
        self.refilled = now;
        self.credit = (self.credit + elapsed * self.bytes_per_second()).min(self.burst());
    }

    pub fn take(&mut self, now: Instant, wanted: usize) -> usize {
        self.refill(now);
        let least = wanted.min(BULK_MIN_CHUNK);
        if wanted == 0 || self.credit < least as f64 {
            return 0;
        }
        let granted = wanted.min(self.credit as usize);
        self.credit -= granted as f64;
        self.granted += granted;
        granted
    }

    pub fn delay(&self, wanted: usize) -> Duration {
        let missing = wanted.min(BULK_MIN_CHUNK) as f64 - self.credit;
        if missing <= 0.0 {
            return Duration::ZERO;
        }
        Duration::from_secs_f64(missing / self.bytes_per_second()).max(Duration::from_millis(1))
    }
}

#[cfg(test)]
mod tests;
