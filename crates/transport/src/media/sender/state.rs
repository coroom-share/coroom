use std::collections::VecDeque;
use std::time::Instant;

use bytes::Bytes;
use coroom_proto::control::Feedback;
use coroom_proto::media::Track;

use crate::media::clock::Clock;
use crate::media::probe::{PROBE_PACES_REMEMBERED, ProbeOutcome};
use crate::media::{HISTORY_GROUPS, INITIAL_REPAIR_RATIO};
use crate::rate::{RateConfig, RateController};

#[derive(Debug)]
pub(super) struct SentGroup {
    pub(super) track: Track,
    pub(super) group: u32,
    pub(super) sources: Vec<Bytes>,
    pub(super) sent_us: u64,
    pub(super) last_nack: Option<(Instant, Vec<u16>)>,
}

#[derive(Debug, Clone)]
pub(super) struct FeedbackSource {
    pub(super) id: u64,
    pub(super) rate: RateController,
    pub(super) repair_ratio: f64,
    pub(super) last_lost: u32,
    pub(super) last_sources: u64,
    pub(super) last_sent_bytes: u64,
    pub(super) last_received: u64,
    pub(super) last_ecn: u64,
    pub(super) last_feedback_ecn: u32,
    pub(super) probe: Option<ProbeOutcome>,
    pub(super) last_feedback: Option<Feedback>,
}

impl FeedbackSource {
    fn new(id: u64, config: RateConfig) -> Self {
        Self {
            id,
            rate: RateController::new(config),
            repair_ratio: INITIAL_REPAIR_RATIO,
            last_lost: 0,
            last_sources: 0,
            last_sent_bytes: 0,
            last_received: 0,
            last_ecn: 0,
            last_feedback_ecn: 0,
            probe: None,
            last_feedback: None,
        }
    }
}

#[derive(Debug)]
pub(super) struct SenderState {
    pub(super) history: VecDeque<SentGroup>,
    pub(super) repair_ratio: f64,
    pub(super) sources: Vec<FeedbackSource>,
    pub(super) epoch_hint: u16,
    pub(super) clock: Clock,
    pub(super) sources_sent: u64,
    pub(super) bytes_sent: u64,
    pub(super) cumulative: VecDeque<(u32, u64, u64)>,
    pub(super) probe_paces: VecDeque<(u32, u32)>,
    pub(super) video_objects: f64,
}

impl SenderState {
    pub(super) fn new(origin: Instant) -> Self {
        Self {
            history: VecDeque::with_capacity(HISTORY_GROUPS + 1),
            repair_ratio: INITIAL_REPAIR_RATIO,
            sources: Vec::new(),
            epoch_hint: 0,
            clock: Clock::with_origin(origin),
            sources_sent: 0,
            bytes_sent: 0,
            cumulative: VecDeque::new(),
            probe_paces: VecDeque::with_capacity(PROBE_PACES_REMEMBERED + 1),
            video_objects: 0.0,
        }
    }

    pub(super) fn limiting(&self) -> Option<&FeedbackSource> {
        self.sources
            .iter()
            .min_by_key(|source| source.rate.target_kbps())
    }

    pub(super) fn target_or(&self, start_kbps: u32) -> u32 {
        self.limiting()
            .map_or(start_kbps, |source| source.rate.target_kbps())
    }

    pub(super) fn source(&self, id: u64) -> Option<&FeedbackSource> {
        self.sources.iter().find(|source| source.id == id)
    }

    pub(super) fn source_mut(&mut self, id: u64, config: RateConfig) -> &mut FeedbackSource {
        let index = match self.sources.iter().position(|source| source.id == id) {
            Some(index) => index,
            None => {
                self.sources.push(FeedbackSource::new(id, config));
                self.sources.len() - 1
            }
        };
        &mut self.sources[index]
    }

    pub(super) fn refresh_repair_ratio(&mut self) {
        self.repair_ratio = if self.sources.is_empty() {
            INITIAL_REPAIR_RATIO
        } else {
            self.sources
                .iter()
                .map(|source| source.repair_ratio)
                .fold(0.0, f64::max)
        };
    }
}
