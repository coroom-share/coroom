use std::time::{Duration, Instant};

use coroom_proto::control::ControlMessage;
use coroom_proto::media::Track;

use super::ReceiverCore;
use crate::media::limits::{MAX_NACKS, keyframe_hold, nack_wait};
use crate::media::probe::PROBE_TIMEOUT;

impl ReceiverCore {
    pub fn poll(&mut self, now: Instant, rtt: Duration) {
        let expired: Vec<u32> = self
            .probes
            .iter()
            .filter(|(_, probe)| now.saturating_duration_since(probe.first) >= PROBE_TIMEOUT)
            .map(|(&train, _)| train)
            .collect();
        for train in expired {
            self.report_probe(train);
        }
        let mut tracks: Vec<Track> = self.next.keys().copied().collect();
        for (&(track, group), state) in self.groups.iter_mut() {
            if !state.open() {
                continue;
            }
            let interval = self
                .track_intervals
                .get(&track)
                .copied()
                .unwrap_or(self.interval);
            if state.nacks < MAX_NACKS && now >= state.nack_at && now < state.deadline {
                if !state.nacked {
                    state.nack_grace = Some(now + rtt / 2);
                }
                state.nacked = true;
                state.nacks += 1;
                let arriving = state.quiet_at.is_some_and(|quiet| now < quiet);
                let missing = match state.count {
                    Some(_) if arriving => state.missing_below_highest(),
                    Some(_) => state.missing(),
                    None => Vec::new(),
                };
                self.outbox.push(ControlMessage::Nack {
                    track,
                    group,
                    missing,
                });
                self.stats.nacks += 1;
                let cap = state.first + nack_wait(track, interval, rtt);
                let extended = now + rtt.mul_f64(1.5) + Duration::from_millis(5);
                state.deadline = state.deadline.max(extended.min(cap));
                state.nack_at = now + rtt.mul_f64(1.25) + Duration::from_millis(2);
            }
            if now >= state.deadline {
                state.expired = true;
                self.stats.dropped += 1;
                if state.count.is_none() {
                    self.stats.lost_objects += 1;
                }
                let held = self.last_keyframe_request.is_some_and(|at| {
                    now.saturating_duration_since(at) < keyframe_hold(interval, rtt)
                });
                if track == Track::Video && (state.keyframe || !held) {
                    self.outbox.push(ControlMessage::KeyframeRequest { group });
                    self.stats.keyframe_requests += 1;
                    self.last_keyframe_request = Some(now);
                }
                tracks.push(track);
            }
        }
        tracks.sort_unstable_by_key(|track| *track as u8);
        tracks.dedup();
        for track in tracks {
            self.deliver(track, now);
        }
    }
}
