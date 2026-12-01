use std::time::{Duration, Instant};

use super::{
    FRAME_US, JITTER_WINDOW, JitterBuffer, JitterStats, MAX_EXTRA_FRAMES, MAX_PACKET, MAX_TARGET,
    SLOTS, Slot,
};

impl JitterBuffer {
    pub fn new() -> Self {
        let empty = Slot {
            used: false,
            seq: 0,
            capture_us: 0,
            flags: 0,
            frames: 1,
            len: 0,
            arrived: Instant::now(),
            redundant: false,
            data: [0; MAX_PACKET],
        };
        let mut buffer = Self {
            slots: vec![empty; SLOTS].into_boxed_slice(),
            origin: Instant::now(),
            next: None,
            highest: None,
            primed: false,
            started: false,
            prime_from: None,
            last_played: None,
            last_capture: None,
            packet_frames: 1,
            elapsed: 1,
            last_pop: None,
            jitter_us: FRAME_US,
            min_transit_us: 0,
            extra_frames: 0,
            redundancy: None,
            level: 0.0,
            nominal: None,
            min_nominal_us: i64::MAX,
            window: 0,
            min_recent_us: i64::MAX,
            recent: 0,
            since_adjust: 0,
            run: 0,
            underrun_run: 0,
            transit: [0; JITTER_WINDOW],
            transit_len: 0,
            transit_pos: 0,
            scratch: [0; JITTER_WINDOW],
            stats: JitterStats::default(),
        };
        buffer.stats.jitter_p99_ms = buffer.jitter_us as f64 / 1000.0;
        buffer.stats.target_ms = buffer.target().as_secs_f64() * 1000.0;
        buffer
    }

    pub fn stats(&self) -> JitterStats {
        self.stats
    }

    pub fn target(&self) -> Duration {
        Duration::from_micros((self.desired_lead_us() + self.packet_us()) as u64)
    }

    pub(super) fn packet_us(&self) -> i64 {
        i64::from(self.packet_frames) * FRAME_US
    }

    pub(super) fn floor_us(&self) -> i64 {
        let max_lead = MAX_TARGET.as_micros() as i64 - self.packet_us();
        self.jitter_us.clamp(0, max_lead.max(0))
    }

    pub(super) fn desired_lead_us(&self) -> i64 {
        let floor = self.floor_us() + self.redundancy_us();
        (floor + i64::from(self.extra_frames) * FRAME_US).max(floor)
    }

    pub fn set_extra_delay(&mut self, extra_ms: i32) {
        let frames = extra_ms.div_euclid(crate::FRAME_DURATION_MS as i32);
        self.extra_frames = frames.clamp(-MAX_EXTRA_FRAMES, MAX_EXTRA_FRAMES);
        self.stats.target_ms = self.target().as_secs_f64() * 1000.0;
    }

    pub fn extra_delay_ms(&self) -> i32 {
        self.extra_frames * crate::FRAME_DURATION_MS as i32
    }

    pub fn extra_delay_range_ms(&self) -> (i32, i32) {
        (0, MAX_EXTRA_FRAMES * crate::FRAME_DURATION_MS as i32)
    }

    pub(super) fn slot(&self, seq: u32) -> Option<&Slot> {
        let slot = &self.slots[seq as usize % SLOTS];
        (slot.used && slot.seq == seq).then_some(slot)
    }

    pub(super) fn take(&mut self, seq: u32) {
        let slot = &mut self.slots[seq as usize % SLOTS];
        if slot.seq == seq {
            slot.used = false;
        }
    }

    pub(super) fn reset(&mut self) {
        for slot in self.slots.iter_mut() {
            slot.used = false;
        }
        self.next = None;
        self.highest = None;
        self.primed = false;
        self.prime_from = None;
        self.last_played = None;
        self.last_capture = None;
        self.level = 0.0;
        self.nominal = None;
    }

    pub(super) fn reset_windows(&mut self) {
        self.nominal = None;
        self.min_nominal_us = i64::MAX;
        self.window = 0;
        self.min_recent_us = i64::MAX;
        self.recent = 0;
        self.since_adjust = 0;
    }
}
