use std::time::{Duration, Instant};

use coroom_proto::media::Track;

use crate::fec::GroupDecoder;
use crate::media::LENGTH_PREFIX;
use crate::media::frame::ReceiverStats;
use crate::media::limits::{DEADLINE_INTERVALS, MAX_DEADLINE_INTERVALS};

#[derive(Debug)]
pub(super) struct GroupState {
    pub(super) keyframe: bool,
    pub(super) count: Option<u16>,
    pub(super) symbol_size: Option<usize>,
    pub(super) sources: Vec<Option<Vec<u8>>>,
    pub(super) have: usize,
    pub(super) direct: usize,
    pub(super) repairs: Vec<(u16, Vec<u8>)>,
    pub(super) decoder: Option<GroupDecoder>,
    pub(super) first: Instant,
    pub(super) deadline: Instant,
    pub(super) nack_at: Instant,
    pub(super) nacked: bool,
    pub(super) nack_grace: Option<Instant>,
    pub(super) nacks: u8,
    last_arrival: Option<Instant>,
    spacing: Option<Duration>,
    pub(super) quiet_at: Option<Instant>,
    pub(super) highest: Option<u16>,
    hole_at: Option<Instant>,
    pub(super) done: Option<(Vec<u8>, Instant)>,
    pub(super) expired: bool,
}

impl GroupState {
    pub(super) fn new(now: Instant, interval: Duration) -> Self {
        Self {
            keyframe: false,
            count: None,
            symbol_size: None,
            sources: Vec::new(),
            have: 0,
            direct: 0,
            repairs: Vec::new(),
            decoder: None,
            first: now,
            deadline: now + interval.mul_f64(DEADLINE_INTERVALS),
            nack_at: now + interval.mul_f64(DEADLINE_INTERVALS / 2.0),
            nacked: false,
            nack_grace: None,
            nacks: 0,
            last_arrival: None,
            spacing: None,
            quiet_at: None,
            highest: None,
            hole_at: None,
            done: None,
            expired: false,
        }
    }

    pub(super) fn open(&self) -> bool {
        self.done.is_none() && !self.expired
    }

    pub(super) fn arrives_directly(&self, now: Instant) -> bool {
        direct_arrival(self.nacked, self.nack_grace, now)
    }

    pub(super) fn missing(&self) -> Vec<u16> {
        missing_in(&self.sources)
    }

    pub(super) fn missing_below_highest(&self) -> Vec<u16> {
        let below = self.highest.map_or(0, usize::from);
        missing_in(&self.sources[..below.min(self.sources.len())])
    }

    pub(super) fn keep_until_nack(&mut self, interval: Duration) {
        if !self.nacked {
            let cap = self.first + interval.mul_f64(MAX_DEADLINE_INTERVALS);
            self.deadline = self.deadline.max((self.nack_at + interval / 4).min(cap));
        }
    }

    pub(super) fn note_arrival(&mut self, now: Instant, interval: Duration) {
        if let Some(last) = self.last_arrival {
            let gap = now.saturating_duration_since(last);
            self.spacing = Some(self.spacing.map_or(gap, |spacing| (spacing * 3 + gap) / 4));
        }
        self.last_arrival = Some(now);
        let holes = self.highest.is_some_and(|highest| {
            self.sources[..usize::from(highest)]
                .iter()
                .any(Option::is_none)
        });
        if holes {
            self.hole_at.get_or_insert(now);
        } else {
            self.hole_at = None;
        }
        if self.nacked {
            return;
        }
        let spacing = self.spacing.unwrap_or(interval / 8);
        let quiet_max = interval / 2;
        let quiet = (spacing * 3).clamp(Duration::from_millis(3).min(quiet_max), quiet_max);
        self.quiet_at = Some(now + quiet);
        self.nack_at = self.nack_at.max(now + quiet);
        if let Some(hole) = self.hole_at {
            let reorder_max = interval / 4;
            let reorder =
                (spacing * 2).clamp(Duration::from_millis(2).min(reorder_max), reorder_max);
            self.nack_at = self.nack_at.min(hole + reorder);
        }
    }
}

fn missing_in(sources: &[Option<Vec<u8>>]) -> Vec<u16> {
    sources
        .iter()
        .enumerate()
        .filter(|(_, source)| source.is_none())
        .map(|(index, _)| index as u16)
        .collect()
}

pub(super) fn direct_arrival(nacked: bool, grace: Option<Instant>, now: Instant) -> bool {
    !nacked || grace.is_some_and(|grace| now < grace)
}

#[derive(Debug)]
pub(super) struct Recent {
    pub(super) track: Track,
    pub(super) group: u32,
    pub(super) received: Vec<bool>,
    pub(super) direct: usize,
    pub(super) nacked: bool,
    pub(super) nack_grace: Option<Instant>,
    pub(super) delivered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Recovery {
    Direct,
    Fec,
}

pub(super) fn finish(
    state: &mut GroupState,
    data: &[u8],
    now: Instant,
    stats: &mut ReceiverStats,
    how: Recovery,
) {
    let payload = data
        .first_chunk::<LENGTH_PREFIX>()
        .map(|prefix| u32::from_be_bytes(*prefix) as usize)
        .and_then(|len| data.get(LENGTH_PREFIX..LENGTH_PREFIX + len));
    match payload {
        Some(payload) => {
            if how == Recovery::Fec {
                stats.recovered_fec += 1;
            } else if state.nacked {
                stats.recovered_nack += 1;
            }
            state.done = Some((payload.to_vec(), now));
        }
        None => {
            stats.invalid += 1;
            state.expired = true;
            stats.dropped += 1;
        }
    }
    state.decoder = None;
}
