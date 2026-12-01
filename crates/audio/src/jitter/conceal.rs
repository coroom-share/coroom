use super::{
    DTX, FRAME_US, FrameRef, JitterBuffer, LOSS_ADVANCE_FRAMES, Lost, Pop, SLOTS, UNDERRUN_CONCEAL,
};

impl JitterBuffer {
    pub(super) fn pop_inner(&mut self) -> Pop<'_> {
        let Some(next) = self.next else {
            return Pop::Wait;
        };
        let queued = self.queued();
        if self.slot(next).is_some() {
            self.take(next);
            self.next = Some(next.wrapping_add(1));
            self.started = true;
            self.run = 0;
            self.underrun_run = 0;
            self.stats.played += 1;
            let slot = &self.slots[next as usize % SLOTS];
            if slot.redundant {
                self.stats.recovered_redundant += 1;
            }
            self.last_played = Some((next, slot.flags));
            self.last_capture = Some((next, slot.capture_us));
            self.elapsed = slot.frames;
            return Pop::Frame(FrameRef {
                seq: next,
                capture_us: slot.capture_us,
                flags: slot.flags,
                frames: slot.frames,
                arrived: slot.arrived,
                data: &slot.data[..usize::from(slot.len)],
            });
        }
        let packet_us = u32::from(self.packet_frames) * FRAME_US as u32;
        let estimate = self.last_capture.map(|(seq, capture)| {
            capture.wrapping_add(next.wrapping_sub(seq).wrapping_mul(packet_us))
        });
        if queued > 0 {
            let frames = self.packet_frames;
            self.next = Some(next.wrapping_add(1));
            self.stats.concealed += 1;
            self.underrun_run = 0;
            self.note_gap(frames);
            self.elapsed = frames;
            let following = next.wrapping_add(1);
            let slot = &self.slots[following as usize % SLOTS];
            let next_packet = (slot.used && slot.seq == following)
                .then(|| (&slot.data[..usize::from(slot.len)], slot.flags));
            return Pop::Plc(Lost {
                seq: next,
                capture_us: estimate,
                next: next_packet,
                stretch: false,
                frames,
            });
        }
        let spoke_last = self.last_played.is_some_and(|(_, flags)| flags & DTX == 0);
        if self.started && spoke_last && self.run < LOSS_ADVANCE_FRAMES {
            let frames = self.packet_frames;
            self.next = Some(next.wrapping_add(1));
            self.stats.concealed += 1;
            self.note_gap(frames);
            self.elapsed = frames;
            return Pop::Plc(Lost {
                seq: next,
                capture_us: estimate,
                next: None,
                stretch: false,
                frames,
            });
        }
        if self.started && spoke_last && self.underrun_run < UNDERRUN_CONCEAL {
            if self.underrun_run == 0 {
                self.stats.underruns += 1;
            }
            self.underrun_run += 1;
            self.note_gap(1);
            return Pop::Plc(Lost {
                seq: next,
                capture_us: estimate,
                next: None,
                stretch: true,
                frames: 1,
            });
        }
        if spoke_last {
            self.note_gap(1);
        }
        self.primed = false;
        self.prime_from = None;
        self.next = None;
        self.highest = None;
        Pop::Wait
    }
}
