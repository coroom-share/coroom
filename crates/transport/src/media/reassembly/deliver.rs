use std::time::{Duration, Instant};

use coroom_proto::control::ControlMessage;
use coroom_proto::media::{ObjectHeader, Track};

use super::ReceiverCore;
use super::group::{Recent, direct_arrival};
use crate::media::frame::CompleteFrame;
use crate::media::limits::{MAX_PLACEHOLDERS, RECENT_GROUPS, keyframe_hold};

impl ReceiverCore {
    fn jump_to_keyframe(&mut self, track: Track) {
        let Some(&next) = self.next.get(&track) else {
            return;
        };
        let Some(keyframe) = self
            .groups
            .range((track, next.wrapping_add(1))..=(track, u32::MAX))
            .filter(|(_, state)| state.keyframe && state.done.is_some() && !state.expired)
            .map(|(&(_, group), _)| group)
            .next_back()
        else {
            return;
        };
        let stale: Vec<u32> = self
            .groups
            .range((track, next)..(track, keyframe))
            .map(|(&(_, group), _)| group)
            .collect();
        for group in stale {
            if self
                .groups
                .remove(&(track, group))
                .is_some_and(|state| state.open())
            {
                self.stats.dropped += 1;
            }
        }
        self.next.insert(track, keyframe);
    }

    fn skip_lost(&mut self, track: Track, group: u32, now: Instant) {
        self.next.insert(track, group.wrapping_add(1));
        self.stats.dropped += 1;
        self.stats.lost_objects += 1;
        let interval = self.track_interval(track);
        let held = self.last_keyframe_request.is_some_and(|at| {
            now.saturating_duration_since(at) < keyframe_hold(interval, Duration::ZERO)
        });
        if track == Track::Video && !held {
            self.outbox.push(ControlMessage::KeyframeRequest { group });
            self.stats.keyframe_requests += 1;
            self.last_keyframe_request = Some(now);
        }
    }

    fn remember(&mut self, recent: Recent) {
        self.recent.push_back(recent);
        while self.recent.len() > RECENT_GROUPS {
            if let Some(old) = self.recent.pop_front() {
                self.stats.lost_objects += (old.received.len() - old.direct) as u64;
            }
        }
    }

    pub(super) fn note_late(&mut self, header: &ObjectHeader, now: Instant) {
        let recent = self
            .recent
            .iter_mut()
            .find(|recent| recent.track == header.track && recent.group == header.group);
        if recent.as_ref().is_some_and(|recent| recent.delivered) {
            self.stats.surplus += 1;
        } else {
            self.stats.late += 1;
        }
        if header.is_repair() {
            return;
        }
        if let Some(recent) = recent
            && let Some(slot) = recent.received.get_mut(usize::from(header.object))
            && !*slot
        {
            *slot = true;
            if direct_arrival(recent.nacked, recent.nack_grace, now) {
                recent.direct += 1;
            }
        }
    }

    pub(super) fn deliver(&mut self, track: Track, now: Instant) {
        self.jump_to_keyframe(track);
        while let Some(&next) = self.next.get(&track) {
            let Some(state) = self.groups.get(&(track, next)) else {
                let newest = self
                    .groups
                    .range((track, next)..=(track, u32::MAX))
                    .next_back()
                    .map(|(&(_, group), _)| group);
                match newest {
                    Some(newest) if newest - next > MAX_PLACEHOLDERS => {
                        self.skip_lost(track, next, now);
                        continue;
                    }
                    _ => return,
                }
            };
            if state.open() {
                return;
            }
            let Some(state) = self.groups.remove(&(track, next)) else {
                return;
            };
            self.next.insert(track, next.wrapping_add(1));
            if state.count.is_some() {
                self.remember(Recent {
                    track,
                    group: next,
                    received: state.sources.iter().map(Option::is_some).collect(),
                    direct: state.direct,
                    nacked: state.nacked,
                    nack_grace: state.nack_grace,
                    delivered: state.done.is_some() && !state.expired,
                });
            }
            let Some((payload, received_at)) = state.done.filter(|_| !state.expired) else {
                continue;
            };
            self.stats.delivered += 1;
            if state.keyframe && track == Track::Video {
                self.last_keyframe_request = None;
            }
            self.ready.push_back(CompleteFrame {
                track,
                group: next,
                keyframe: state.keyframe,
                payload,
                first_arrival: state.first,
                received_at,
            });
        }
    }
}
