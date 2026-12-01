use std::time::Instant;

use super::{
    FRAME_US, JITTER_PERCENTILE, JITTER_WINDOW, JitterBuffer, MAX_PACKET, MAX_PACKET_FRAMES,
    MIN_SAMPLES, SLOTS, seq_after,
};

impl JitterBuffer {
    pub fn push(
        &mut self,
        seq: u32,
        capture_us: u32,
        flags: u8,
        packet: &[u8],
        arrived: Instant,
    ) -> bool {
        self.push_frames(seq, capture_us, flags, 1, packet, arrived)
    }

    pub fn push_frames(
        &mut self,
        seq: u32,
        capture_us: u32,
        flags: u8,
        frames: u8,
        packet: &[u8],
        arrived: Instant,
    ) -> bool {
        let frames = frames.clamp(1, MAX_PACKET_FRAMES);
        if packet.is_empty() || packet.len() > MAX_PACKET {
            return false;
        }
        if let Some(next) = self.next {
            if seq_after(next, seq) {
                self.stats.late += 1;
                self.record_transit(capture_us, frames, arrived);
                self.min_nominal_us = i64::MIN;
                self.min_recent_us = i64::MIN;
                return false;
            }
            if seq.wrapping_sub(next) as usize >= SLOTS {
                self.reset();
            }
        }
        if self.slot(seq).is_some() {
            self.stats.duplicates += 1;
            return false;
        }
        let slot = &mut self.slots[seq as usize % SLOTS];
        slot.used = true;
        slot.seq = seq;
        slot.capture_us = capture_us;
        slot.flags = flags;
        slot.frames = frames;
        slot.len = packet.len() as u16;
        slot.arrived = arrived;
        slot.redundant = false;
        slot.data[..packet.len()].copy_from_slice(packet);
        self.stats.received += 1;
        self.packet_frames = frames;
        if self.next.is_none() {
            self.next = Some(seq);
        }
        if self.highest.is_none_or(|highest| seq_after(seq, highest)) {
            self.highest = Some(seq);
        }
        if !self.primed && self.prime_from.is_none() {
            self.prime_from = Some(arrived);
        }
        self.record_transit(capture_us, frames, arrived);
        true
    }

    pub(super) fn record_transit(&mut self, capture_us: u32, frames: u8, arrived: Instant) {
        let transit = self.transit_us(capture_us, arrived);
        for _ in 0..frames {
            self.transit[self.transit_pos] = transit;
            self.transit_pos = (self.transit_pos + 1) % JITTER_WINDOW;
        }
        self.transit_len = (self.transit_len + usize::from(frames)).min(JITTER_WINDOW);
    }

    pub(super) fn transit_us(&self, capture_us: u32, arrived: Instant) -> i64 {
        let arrived_us = arrived.saturating_duration_since(self.origin).as_micros() as u32;
        i64::from(arrived_us.wrapping_sub(capture_us) as i32)
    }

    pub(super) fn update_target(&mut self) {
        let n = self.transit_len;
        if n == 0 {
            self.jitter_us = FRAME_US;
        } else {
            let window = &mut self.scratch[..n];
            window.copy_from_slice(&self.transit[..n]);
            window.sort_unstable();
            let min = window[0];
            self.min_transit_us = min;
            let rank = |p: f64| window[((p * n as f64).ceil() as usize).clamp(1, n) - 1] - min;
            self.stats.jitter_p95_ms = rank(0.95).max(0) as f64 / 1000.0;
            self.jitter_us = if n < MIN_SAMPLES {
                (window[n - 1] - min).max(FRAME_US)
            } else {
                let index = ((JITTER_PERCENTILE * n as f64).ceil() as usize)
                    .min(n - 2)
                    .clamp(1, n);
                (window[index - 1] - min).max(0)
            };
        }
        self.stats.jitter_p99_ms = self.jitter_us as f64 / 1000.0;
        self.stats.target_ms = self.target().as_secs_f64() * 1000.0;
    }

    pub(super) fn queued(&self) -> i32 {
        match (self.next, self.highest) {
            (Some(next), Some(highest)) if !seq_after(next, highest) => {
                let packets = highest.wrapping_sub(next) as usize + 1;
                (0..packets as u32)
                    .map(|i| {
                        let seq = next.wrapping_add(i);
                        i32::from(
                            self.slot(seq)
                                .map_or(self.packet_frames, |slot| slot.frames),
                        )
                    })
                    .sum()
            }
            _ => 0,
        }
    }

    pub(super) fn note_gap(&mut self, frames: u8) {
        if self.started {
            self.run += u32::from(frames);
            self.stats.max_gap_frames = self.stats.max_gap_frames.max(self.run);
        }
    }

    pub fn note_recovery(&mut self, recovery: crate::codec::Recovery) {
        match recovery {
            crate::codec::Recovery::Fec => self.stats.recovered_fec += 1,
            crate::codec::Recovery::Dred => self.stats.recovered_dred += 1,
            crate::codec::Recovery::Plc => {}
        }
    }
}
