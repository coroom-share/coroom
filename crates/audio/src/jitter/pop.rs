use std::time::Instant;

use super::{
    ADJUST_PERIOD_FRAMES, DTX, FRAME_US, JitterBuffer, Lost, PRIME_GUARD_US, Pop,
    TRIM_HYSTERESIS_US, TRIM_WINDOW_FRAMES,
};

impl JitterBuffer {
    pub fn pop(&mut self, now: Instant) -> Pop<'_> {
        let elapsed = u32::from(self.elapsed.max(1));
        self.elapsed = 1;
        self.update_target();
        let Some(next) = self.next else {
            if self.started && self.last_played.is_none_or(|(_, flags)| flags & DTX == 0) {
                self.note_gap(1);
            }
            return Pop::Wait;
        };
        let queued = self.queued();
        let desired = self.desired_lead_us();
        let head = self.slot(next).map(|slot| {
            let lead = now.saturating_duration_since(slot.arrived).as_micros() as i64;
            let jitter =
                (self.transit_us(slot.capture_us, slot.arrived) - self.min_transit_us).max(0);
            (i64::from(slot.frames), lead, lead + jitter)
        });
        if !self.primed {
            let ready = head.is_some_and(|(_, _, nominal)| nominal >= desired + PRIME_GUARD_US)
                || self.prime_from.is_some_and(|from| {
                    now.saturating_duration_since(from).as_micros() as i64
                        >= desired + PRIME_GUARD_US
                })
                || i64::from(queued) * FRAME_US >= desired + self.packet_us();
            if !ready {
                if self.started && self.last_played.is_none_or(|(_, flags)| flags & DTX == 0) {
                    self.note_gap(1);
                }
                return Pop::Wait;
            }
            self.primed = true;
            self.level = f64::from(queued);
            self.last_pop = None;
            self.reset_windows();
        }
        let device_stall_us = self.last_pop.map_or(0, |previous| {
            now.saturating_duration_since(previous).as_micros() as i64
                - i64::from(elapsed) * FRAME_US
        });
        let stalled = device_stall_us >= FRAME_US;
        self.last_pop = Some(now);
        for _ in 0..elapsed {
            self.level = self.level * 0.9 + f64::from(queued) * 0.1;
        }
        self.stats.level_frames = self.level;
        if self.window >= TRIM_WINDOW_FRAMES {
            self.window = 0;
            self.min_nominal_us = i64::MAX;
        }
        self.window += elapsed;
        if self.recent >= ADJUST_PERIOD_FRAMES {
            self.recent = 0;
            self.min_recent_us = i64::MAX;
        }
        self.recent += elapsed;
        if let Some((_, lead, nominal)) = head {
            self.min_nominal_us = self.min_nominal_us.min(nominal);
            self.min_recent_us = self.min_recent_us.min(nominal);
            let nominal = nominal as f64;
            self.nominal = Some(
                self.nominal
                    .map_or(nominal, |previous| previous * 0.9 + nominal * 0.1),
            );
            self.stats.lead_ms = lead as f64 / 1000.0;
        }
        self.since_adjust = self.since_adjust.saturating_add(elapsed);
        let adjust = self.since_adjust >= ADJUST_PERIOD_FRAMES;

        if let Some((head_frames, _, nominal)) = head {
            let head_us = head_frames * FRAME_US;
            let surplus = self
                .min_recent_us
                .saturating_sub(desired)
                .saturating_sub(FRAME_US);
            let burst = self.recent >= ADJUST_PERIOD_FRAMES && surplus >= head_us;
            let one_extra = self.window >= TRIM_WINDOW_FRAMES
                && self.min_nominal_us.saturating_sub(desired) >= head_us + TRIM_HYSTERESIS_US;
            let stall_surplus = nominal.saturating_sub(desired);
            let stall = stalled && stall_surplus >= head_us;
            if ((adjust && (burst || one_extra)) || stall) && i64::from(queued) > head_frames {
                let mut budget = match (stall, burst) {
                    (true, true) => (stall_surplus / head_us).max(surplus / head_us),
                    (true, false) => stall_surplus / head_us,
                    (false, true) => surplus / head_us,
                    (false, false) => 1,
                };
                let mut seq = next;
                while budget > 0 {
                    let Some(frames) = self.slot(seq).map(|slot| i64::from(slot.frames)) else {
                        break;
                    };
                    if i64::from(self.queued()) <= frames {
                        break;
                    }
                    self.take(seq);
                    seq = seq.wrapping_add(1);
                    self.next = Some(seq);
                    self.stats.trimmed += 1;
                    self.level -= frames as f64;
                    budget -= 1;
                }
                self.reset_windows();
                return self.pop_inner();
            }
        }
        let critical = self.min_recent_us != i64::MIN && self.min_recent_us < desired - FRAME_US;
        let short = self.nominal.is_some_and(|nominal| nominal < desired as f64);
        if (critical || (adjust && short)) && queued > 0 {
            self.stats.stretched += 1;
            self.level += 1.0;
            self.reset_windows();
            return Pop::Plc(Lost {
                seq: next,
                capture_us: None,
                next: None,
                stretch: true,
                frames: 1,
            });
        }
        self.pop_inner()
    }
}
