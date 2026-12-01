use std::time::Instant;

use super::{
    JitterBuffer, MAX_PACKET, MAX_PACKET_FRAMES, MAX_REDUNDANT_LEAD, REDUNDANCY_HOLD, SLOTS,
    seq_after,
};

impl JitterBuffer {
    pub fn push_redundant(
        &mut self,
        seq: u32,
        capture_us: u32,
        flags: u8,
        frames: u8,
        packet: &[u8],
        arrived: Instant,
    ) -> bool {
        self.note_redundancy(seq);
        let Some(next) = self.next else {
            return false;
        };
        if packet.is_empty()
            || packet.len() > MAX_PACKET
            || seq_after(next, seq)
            || seq.wrapping_sub(next) as usize >= SLOTS
            || self.highest.is_none_or(|highest| seq_after(seq, highest))
            || self.slot(seq).is_some()
        {
            return false;
        }
        let slot = &mut self.slots[seq as usize % SLOTS];
        slot.used = true;
        slot.seq = seq;
        slot.capture_us = capture_us;
        slot.flags = flags;
        slot.frames = frames.clamp(1, MAX_PACKET_FRAMES);
        slot.len = packet.len() as u16;
        slot.arrived = arrived;
        slot.redundant = true;
        slot.data[..packet.len()].copy_from_slice(packet);
        true
    }

    fn note_redundancy(&mut self, seq: u32) {
        let Some(highest) = self.highest else {
            return;
        };
        let distance = highest.wrapping_sub(seq).min(MAX_REDUNDANT_LEAD);
        let depth = match self.redundancy {
            Some((depth, until)) if !seq_after(highest, until) => depth.max(distance),
            _ => distance,
        };
        self.redundancy = Some((depth, highest.wrapping_add(REDUNDANCY_HOLD)));
    }

    pub(super) fn redundancy_us(&self) -> i64 {
        match (self.redundancy, self.highest) {
            (Some((depth, until)), Some(highest)) if !seq_after(highest, until) => {
                i64::from(depth) * self.packet_us()
            }
            _ => 0,
        }
    }
}
