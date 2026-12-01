use std::time::Instant;

use coroom_proto::media::{ObjectHeader, Track};

use super::ReceiverCore;
use super::decode::complete;
use super::group::GroupState;
use crate::media::KEYFRAME_PACING_INTERVALS;
use crate::media::limits::{
    MAX_DEADLINE_INTERVALS, MAX_OPEN_GROUPS, MAX_OWD_SAMPLES, MAX_PENDING_OBJECTS,
    MAX_PLACEHOLDERS, RESET_DISTANCE,
};

impl ReceiverCore {
    pub fn push(&mut self, datagram: &[u8], now: Instant, arrival_remote: Option<i32>) {
        let Ok((header, payload)) = ObjectHeader::parse_datagram(datagram) else {
            self.stats.invalid += 1;
            return;
        };
        if header.track == Track::Probe {
            self.probe_datagram(&header, datagram.len(), now);
            return;
        }
        self.stats.received_bytes += datagram.len() as u64;
        self.stats.received_objects += 1;
        let (track, group) = (header.track, header.group);
        let Some(next) = self.admit(&header, now) else {
            return;
        };
        self.highest_group = self.highest_group.max(group);

        let interval = self.track_interval(track);
        for missing in group.saturating_sub(MAX_PLACEHOLDERS).max(next)..group {
            if self.open_groups(track) + 1 >= MAX_OPEN_GROUPS {
                break;
            }
            self.groups
                .entry((track, missing))
                .or_insert_with(|| GroupState::new(now, interval));
        }

        let state = self
            .groups
            .entry((track, group))
            .or_insert_with(|| GroupState::new(now, interval));
        if !state.open() {
            if state.expired {
                self.stats.late += 1;
            } else {
                self.stats.surplus += 1;
            }
            let index = usize::from(header.object);
            if !header.is_repair()
                && state.count == Some(header.object_count)
                && state.sources.get(index).is_some_and(Option::is_none)
            {
                state.sources[index] = Some(Vec::new());
                if state.arrives_directly(now) {
                    state.direct += 1;
                }
            }
            return;
        }
        if state.count.is_none() {
            state.count = Some(header.object_count);
            state.sources = vec![None; usize::from(header.object_count)];
            state.keyframe = header.is_keyframe();
            if state.keyframe {
                let pacing = interval * KEYFRAME_PACING_INTERVALS;
                state.deadline = state.deadline.max(state.first + pacing + interval / 2);
            }
            if let Some(arrival) = arrival_remote.filter(|_| !state.nacked)
                && self.owd_pending.len() < MAX_OWD_SAMPLES
            {
                self.owd_pending.push((group, arrival));
            }
        }
        if state.count != Some(header.object_count) || state.keyframe != header.is_keyframe() {
            self.stats.invalid += 1;
            return;
        }
        let is_last_source = !header.is_repair() && header.object + 1 == header.object_count;
        if !is_last_source {
            match state.symbol_size {
                Some(size) if size != payload.len() => {
                    self.stats.invalid += 1;
                    return;
                }
                Some(_) => {}
                None => state.symbol_size = Some(payload.len()),
            }
        }
        if !state.nacked {
            let cap = state.first + interval.mul_f64(MAX_DEADLINE_INTERVALS);
            state.deadline = state.deadline.max((now + interval / 2).min(cap));
        }
        if !store(state, &header, payload, now, interval) {
            return;
        }
        complete(state, &header, payload, now, &mut self.stats);
        self.deliver(track, now);
    }

    fn admit(&mut self, header: &ObjectHeader, now: Instant) -> Option<u32> {
        let (track, group) = (header.track, header.group);
        let next = *self.next.entry(track).or_insert(group);
        if group < next {
            self.note_late(header, now);
            return None;
        }
        if group - next > RESET_DISTANCE {
            self.groups.retain(|(t, _), _| *t != track);
            self.next.insert(track, group);
        }
        let next = self.next.get(&track).copied().unwrap_or(group);
        if !self.groups.contains_key(&(track, group)) && self.open_groups(track) >= MAX_OPEN_GROUPS
        {
            self.deliver(track, now);
        }
        let known = self.groups.get(&(track, group));
        let full = known.is_none() && self.open_groups(track) >= MAX_OPEN_GROUPS;
        let over_budget = known.is_none_or(|state| state.count.is_none())
            && self.pending_objects() + usize::from(header.object_count) > MAX_PENDING_OBJECTS;
        if full || over_budget {
            self.stats.invalid += 1;
            return None;
        }
        Some(next)
    }
}

fn store(
    state: &mut GroupState,
    header: &ObjectHeader,
    payload: &[u8],
    now: Instant,
    interval: std::time::Duration,
) -> bool {
    if header.is_repair() {
        let count = usize::from(header.object_count);
        if state.repairs.len() >= count
            || state
                .repairs
                .iter()
                .any(|(index, _)| *index == header.object)
        {
            return false;
        }
        state.repairs.push((header.object, payload.to_vec()));
    } else {
        let slot = &mut state.sources[usize::from(header.object)];
        if slot.is_some() {
            return false;
        }
        *slot = Some(payload.to_vec());
        state.have += 1;
        if state.arrives_directly(now) {
            state.direct += 1;
        }
        state.highest = state.highest.max(Some(header.object));
    }
    state.note_arrival(now, interval);
    state.keep_until_nack(interval);
    true
}
