use std::collections::VecDeque;
use std::time::{Duration, Instant};

use coroom_proto::control::ControlMessage;

const CLOCK_SAMPLES: usize = 8;

const OFFSET_WINDOW: usize = 32;

const MAX_OFFSET_SLEW_US_PER_S: f64 = 100.0;

#[derive(Debug)]
pub struct Clock {
    origin: Instant,
    samples: VecDeque<(Duration, i64)>,
    offset: Option<(f64, Instant)>,
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock {
    pub fn new() -> Self {
        Self::with_origin(Instant::now())
    }

    pub fn with_origin(origin: Instant) -> Self {
        Self {
            origin,
            samples: VecDeque::with_capacity(OFFSET_WINDOW),
            offset: None,
        }
    }

    pub fn origin(&self) -> Instant {
        self.origin
    }

    pub fn at_us(&self, at: Instant) -> u64 {
        at.saturating_duration_since(self.origin).as_micros() as u64
    }

    pub fn now_us(&self) -> u64 {
        self.at_us(Instant::now())
    }

    pub fn ping(&self) -> ControlMessage {
        ControlMessage::Ping { t: self.now_us() }
    }

    pub fn pong(&self, t: u64) -> ControlMessage {
        ControlMessage::Pong {
            t,
            t_recv: self.now_us(),
        }
    }

    pub fn on_pong(&mut self, now: Instant, t: u64, t_recv: u64) {
        let now_us = self.at_us(now);
        if t > now_us {
            return;
        }
        let rtt = now_us - t;
        let offset = t_recv as i64 - (t + rtt / 2) as i64;
        if self.samples.len() == OFFSET_WINDOW {
            self.samples.pop_front();
        }
        self.samples.push_back((Duration::from_micros(rtt), offset));
        if self.samples.len() < CLOCK_SAMPLES {
            return;
        }
        let Some(estimate) = self.min_rtt_offset() else {
            return;
        };
        let estimate = estimate as f64;
        self.offset = Some(match self.offset {
            None => (estimate, now),
            Some((current, at)) => {
                let step =
                    MAX_OFFSET_SLEW_US_PER_S * now.saturating_duration_since(at).as_secs_f64();
                (current + (estimate - current).clamp(-step, step), now)
            }
        });
    }

    fn min_rtt_offset(&self) -> Option<i64> {
        self.samples
            .iter()
            .min_by_key(|(rtt, _)| *rtt)
            .map(|(_, offset)| *offset)
    }

    pub fn rtt(&self) -> Option<Duration> {
        let mut rtts: Vec<Duration> = self
            .samples
            .iter()
            .rev()
            .take(CLOCK_SAMPLES)
            .map(|(rtt, _)| *rtt)
            .collect();
        rtts.sort_unstable();
        rtts.get(rtts.len() / 2).copied()
    }

    pub fn offset_us(&self) -> Option<i64> {
        match self.offset {
            Some((offset, _)) => Some(offset.round() as i64),
            None => self.min_rtt_offset(),
        }
    }

    pub fn remote_us_i32(&self, at: Instant) -> Option<i32> {
        if self.samples.len() < CLOCK_SAMPLES {
            return None;
        }
        let offset = self.offset_us()?;
        Some((self.at_us(at) as i64).wrapping_add(offset) as u32 as i32)
    }
}

#[cfg(test)]
mod tests;
