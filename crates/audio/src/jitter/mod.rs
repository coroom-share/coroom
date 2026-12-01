use std::time::{Duration, Instant};

use crate::FRAME_DURATION;

mod buffer;
mod conceal;
mod pop;
mod push;
mod redundant;
mod types;

#[cfg(test)]
mod tests;

pub use types::{FrameRef, JitterStats, Lost, Pop};

pub const SLOTS: usize = 64;

pub const MAX_PACKET: usize = 1500;

pub const MIN_TARGET: Duration = FRAME_DURATION;

pub const MAX_TARGET: Duration = Duration::from_millis(60);

pub const JITTER_WINDOW: usize = 200;

pub const MAX_PACKET_FRAMES: u8 = 2;

pub const MAX_REDUNDANT_LEAD: u32 = 2;

pub const ADJUST_PERIOD_FRAMES: u32 = 10;

pub const TRIM_WINDOW_FRAMES: u32 = 100;

const LOSS_ADVANCE_FRAMES: u32 = 2;

const UNDERRUN_CONCEAL: u32 = 20;

const MAX_EXTRA_FRAMES: i32 = 20;

const MIN_SAMPLES: usize = 10;

const REDUNDANCY_HOLD: u32 = 500;

const JITTER_PERCENTILE: f64 = 0.99;

const TRIM_HYSTERESIS_US: i64 = FRAME_US / 5;

const PRIME_GUARD_US: i64 = TRIM_HYSTERESIS_US;

const FRAME_US: i64 = FRAME_DURATION.as_micros() as i64;

const fn seq_after(a: u32, b: u32) -> bool {
    a != b && a.wrapping_sub(b) < 0x8000_0000
}

#[derive(Clone)]
struct Slot {
    used: bool,
    seq: u32,
    capture_us: u32,
    flags: u8,
    frames: u8,
    len: u16,
    arrived: Instant,
    redundant: bool,
    data: [u8; MAX_PACKET],
}

pub const DTX: u8 = 0b0000_0001;

pub const FEC: u8 = 0b0000_0010;

pub const DRED: u8 = 0b0000_0100;

pub struct JitterBuffer {
    slots: Box<[Slot]>,
    origin: Instant,
    next: Option<u32>,
    highest: Option<u32>,
    primed: bool,
    started: bool,
    prime_from: Option<Instant>,
    last_played: Option<(u32, u8)>,
    last_capture: Option<(u32, u32)>,
    packet_frames: u8,
    elapsed: u8,
    last_pop: Option<Instant>,
    jitter_us: i64,
    min_transit_us: i64,
    extra_frames: i32,
    redundancy: Option<(u32, u32)>,
    level: f64,
    nominal: Option<f64>,
    min_nominal_us: i64,
    window: u32,
    min_recent_us: i64,
    recent: u32,
    since_adjust: u32,
    run: u32,
    underrun_run: u32,
    transit: [i64; JITTER_WINDOW],
    transit_len: usize,
    transit_pos: usize,
    scratch: [i64; JITTER_WINDOW],
    stats: JitterStats,
}

impl std::fmt::Debug for JitterBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JitterBuffer")
            .field("next", &self.next)
            .field("primed", &self.primed)
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl Default for JitterBuffer {
    fn default() -> Self {
        Self::new()
    }
}
