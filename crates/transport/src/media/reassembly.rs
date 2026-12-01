use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::{Duration, Instant};

use coroom_proto::control::{ControlMessage, Feedback};
use coroom_proto::media::Track;

use super::frame::{CompleteFrame, ReceiverStats};
use super::limits::{MAX_NACKS, MAX_TRACK_INTERVAL, MIN_TRACK_INTERVAL};
use super::probe::{PROBE_TIMEOUT, ProbeOutcome};

mod decode;
mod deliver;
mod group;
mod poll;
mod probe;
mod push;

use group::{GroupState, Recent};
use probe::ProbeState;

#[derive(Debug)]
pub struct ReceiverCore {
    interval: Duration,
    track_intervals: HashMap<Track, Duration>,
    groups: BTreeMap<(Track, u32), GroupState>,
    recent: VecDeque<Recent>,
    next: HashMap<Track, u32>,
    ready: VecDeque<CompleteFrame>,
    outbox: Vec<ControlMessage>,
    stats: ReceiverStats,
    highest_group: u32,
    owd_pending: Vec<(u32, i32)>,
    last_keyframe_request: Option<Instant>,
    probes: BTreeMap<u32, ProbeState>,
    last_probe: Option<ProbeOutcome>,
}

impl ReceiverCore {
    pub fn new(frame_interval: Duration) -> Self {
        Self {
            interval: frame_interval,
            track_intervals: HashMap::new(),
            groups: BTreeMap::new(),
            recent: VecDeque::new(),
            next: HashMap::new(),
            ready: VecDeque::new(),
            outbox: Vec::new(),
            stats: ReceiverStats::default(),
            highest_group: 0,
            owd_pending: Vec::new(),
            last_keyframe_request: None,
            probes: BTreeMap::new(),
            last_probe: None,
        }
    }

    pub fn set_track_interval(&mut self, track: Track, interval: Duration) {
        let interval = interval.clamp(MIN_TRACK_INTERVAL, MAX_TRACK_INTERVAL);
        self.track_intervals.insert(track, interval);
    }

    pub fn resync(&mut self, track: Track) {
        self.groups.retain(|(t, _), _| *t != track);
        self.ready.retain(|frame| frame.track != track);
        self.next.remove(&track);
        if track == Track::Video {
            self.last_keyframe_request = None;
        }
    }

    pub fn track_interval(&self, track: Track) -> Duration {
        self.track_intervals
            .get(&track)
            .copied()
            .unwrap_or(self.interval)
    }

    pub fn stats(&self) -> ReceiverStats {
        self.stats
    }

    pub fn last_probe(&self) -> Option<ProbeOutcome> {
        self.last_probe
    }

    pub fn pop_frame(&mut self) -> Option<CompleteFrame> {
        self.ready.pop_front()
    }

    pub fn take_messages(&mut self) -> Vec<ControlMessage> {
        std::mem::take(&mut self.outbox)
    }

    pub fn next_timer(&self) -> Option<Instant> {
        self.groups
            .values()
            .filter(|group| group.open())
            .map(|group| {
                if group.nacks >= MAX_NACKS {
                    group.deadline
                } else {
                    group.nack_at.min(group.deadline)
                }
            })
            .chain(
                self.probes
                    .values()
                    .map(|probe| probe.first + PROBE_TIMEOUT),
            )
            .min()
    }

    pub fn feedback(&mut self) -> Feedback {
        Feedback {
            highest_group: self.highest_group,
            received_bytes: self.stats.received_bytes,
            lost_objects: self.stats.lost_objects.min(u64::from(u32::MAX)) as u32,
            owd_samples: std::mem::take(&mut self.owd_pending),
            ecn_ce: 0,
        }
    }

    fn open_groups(&self, track: Track) -> usize {
        self.groups.range((track, 0)..=(track, u32::MAX)).count()
    }

    pub fn pending_objects(&self) -> usize {
        self.groups.values().map(|state| state.sources.len()).sum()
    }

    pub fn open_group_count(&self) -> usize {
        self.groups.len()
    }
}

#[cfg(test)]
mod tests;
