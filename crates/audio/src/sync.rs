use std::time::{Duration, Instant};

use crate::FRAME_DURATION_MS;

pub const VIDEO_WINDOW: usize = 256;

pub const OFFSET_WINDOW: usize = 512;

pub const MAX_PAIR_DISTANCE: Duration = Duration::from_millis(100);

pub const MAX_ADJUST_MS: i32 = 200;

pub const DEFAULT_MAX_DELAY: Duration = Duration::from_millis(60);

pub const RECOMMEND_PERIOD: Duration = Duration::from_millis(100);

const SMOOTHING: f64 = 0.05;

const DEADBAND_US: f64 = (FRAME_DURATION_MS as f64) * 1000.0 / 2.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AvStats {
    pub samples: usize,
    pub p50_abs_ms: f64,
    pub p95_abs_ms: f64,
    pub offset_ms: f64,
    pub adjust_ms: i32,
}

#[derive(Debug, Clone)]
pub struct AvSync {
    video: [(Instant, Instant); VIDEO_WINDOW],
    video_len: usize,
    video_pos: usize,
    offsets: [i64; OFFSET_WINDOW],
    offsets_len: usize,
    offsets_pos: usize,
    smoothed: Option<f64>,
    adjust_ms: i32,
    limits: (i32, i32),
    max_delay_ms: i32,
}

impl Default for AvSync {
    fn default() -> Self {
        Self::new()
    }
}

impl AvSync {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            video: [(now, now); VIDEO_WINDOW],
            video_len: 0,
            video_pos: 0,
            offsets: [0; OFFSET_WINDOW],
            offsets_len: 0,
            offsets_pos: 0,
            smoothed: None,
            adjust_ms: 0,
            limits: (-MAX_ADJUST_MS, Self::delay_ms(DEFAULT_MAX_DELAY)),
            max_delay_ms: Self::delay_ms(DEFAULT_MAX_DELAY),
        }
    }

    fn delay_ms(delay: Duration) -> i32 {
        i32::try_from(delay.as_millis()).unwrap_or(i32::MAX)
    }

    pub fn set_max_delay(&mut self, max_delay: Duration) {
        self.max_delay_ms = Self::delay_ms(max_delay);
        let (min, max) = self.limits;
        self.set_limits(min, max.max(self.max_delay_ms));
    }

    pub fn max_delay(&self) -> Duration {
        Duration::from_millis(self.max_delay_ms.max(0) as u64)
    }

    pub fn set_limits(&mut self, min_ms: i32, max_ms: i32) {
        let min = min_ms.clamp(-MAX_ADJUST_MS, 0);
        let max = max_ms.clamp(0, self.max_delay_ms.max(0));
        self.limits = (min, max);
        self.adjust_ms = self.adjust_ms.clamp(min, max);
    }

    pub fn on_video(&mut self, captured: Instant, presented: Instant) {
        self.video[self.video_pos] = (captured, presented);
        self.video_pos = (self.video_pos + 1) % VIDEO_WINDOW;
        self.video_len = (self.video_len + 1).min(VIDEO_WINDOW);
    }

    fn video_latency_near(&self, captured: Instant) -> Option<Duration> {
        let distance = |at: Instant| {
            if at > captured {
                at - captured
            } else {
                captured - at
            }
        };
        self.video[..self.video_len]
            .iter()
            .min_by_key(|(at, _)| distance(*at))
            .filter(|(at, _)| distance(*at) <= MAX_PAIR_DISTANCE)
            .map(|(at, presented)| presented.saturating_duration_since(*at))
    }

    pub fn on_audio(&mut self, captured: Instant, played: Instant) -> Option<i64> {
        let video = self.video_latency_near(captured)?;
        let audio = played.saturating_duration_since(captured);
        let offset = audio.as_micros() as i64 - video.as_micros() as i64;
        self.offsets[self.offsets_pos] = offset;
        self.offsets_pos = (self.offsets_pos + 1) % OFFSET_WINDOW;
        self.offsets_len = (self.offsets_len + 1).min(OFFSET_WINDOW);
        self.smoothed = Some(match self.smoothed {
            Some(previous) => previous * (1.0 - SMOOTHING) + offset as f64 * SMOOTHING,
            None => offset as f64,
        });
        Some(offset)
    }

    pub fn offset_ms(&self) -> Option<f64> {
        self.smoothed.map(|us| us / 1000.0)
    }

    pub fn recommend(&mut self) -> i32 {
        let Some(offset) = self.smoothed else {
            return self.adjust_ms;
        };
        let step = FRAME_DURATION_MS as i32;
        let (min, max) = self.limits;
        let wanted = if offset < -DEADBAND_US {
            (self.adjust_ms + step).min(max)
        } else if offset > DEADBAND_US {
            (self.adjust_ms - step).max(min)
        } else {
            self.adjust_ms
        };
        let moved = wanted - self.adjust_ms;
        if moved != 0 {
            self.adjust_ms = wanted;
            self.smoothed = Some(offset + f64::from(moved) * 1000.0);
        }
        self.adjust_ms
    }

    pub fn adjust_ms(&self) -> i32 {
        self.adjust_ms
    }

    pub fn stats(&self) -> AvStats {
        let mut window = [0u64; OFFSET_WINDOW];
        let samples = &mut window[..self.offsets_len];
        for (out, us) in samples.iter_mut().zip(&self.offsets[..self.offsets_len]) {
            *out = us.unsigned_abs();
        }
        samples.sort_unstable();
        let rank = |p: f64| -> f64 {
            if samples.is_empty() {
                return 0.0;
            }
            let index =
                ((p / 100.0 * samples.len() as f64).ceil() as usize).clamp(1, samples.len());
            samples[index - 1] as f64 / 1000.0
        };
        AvStats {
            samples: samples.len(),
            p50_abs_ms: rank(50.0),
            p95_abs_ms: rank(95.0),
            offset_ms: self.offset_ms().unwrap_or(0.0),
            adjust_ms: self.adjust_ms,
        }
    }
}

#[cfg(test)]
mod tests;
