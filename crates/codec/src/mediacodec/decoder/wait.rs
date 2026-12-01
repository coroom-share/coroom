use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::pts::Pending;
use super::{GAP_WINDOW, KEYFRAME_WINDOW, OUTPUT_WAIT_LIMIT, PIPELINE_EVIDENCE};
use crate::StreamHint;

#[derive(Debug, Clone, Default)]
struct Recent {
    values: VecDeque<Duration>,
    limit: usize,
}

impl Recent {
    fn new(limit: usize) -> Self {
        Self {
            values: VecDeque::with_capacity(limit),
            limit,
        }
    }

    fn push(&mut self, value: Duration) {
        if self.values.len() == self.limit {
            self.values.pop_front();
        }
        self.values.push_back(value);
    }

    fn median(&self) -> Option<Duration> {
        let mut sorted: Vec<Duration> = self.values.iter().copied().collect();
        sorted.sort_unstable();
        sorted.get(sorted.len() / 2).copied()
    }

    fn max(&self) -> Option<Duration> {
        self.values.iter().copied().max()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    BeforeQueue,
    AfterQueue,
}

#[derive(Debug, Clone)]
pub(crate) struct WaitPolicy {
    last_arrival: Option<Instant>,
    gaps: Recent,
    hint: Option<Duration>,
    keyframe_latency: Recent,
    late_in_a_row: u32,
    pipelined: bool,
}

impl WaitPolicy {
    pub(crate) fn new(hint: Option<StreamHint>) -> Self {
        Self {
            last_arrival: None,
            gaps: Recent::new(GAP_WINDOW),
            hint: hint
                .filter(|hint| hint.fps > 0)
                .map(|hint| Duration::from_secs(1) / hint.fps),
            keyframe_latency: Recent::new(KEYFRAME_WINDOW),
            late_in_a_row: 0,
            pipelined: false,
        }
    }

    pub(crate) fn note_arrival(&mut self, at: Instant) {
        if let Some(last) = self.last_arrival {
            let gap = at.saturating_duration_since(last);
            if !gap.is_zero() {
                self.gaps.push(gap);
            }
        }
        self.last_arrival = Some(at);
    }

    pub(crate) fn interval(&self) -> Option<Duration> {
        self.gaps.median().or(self.hint)
    }

    pub(crate) fn pipelined(&self) -> bool {
        self.pipelined
    }

    pub(crate) fn output_wait(&self, keyframe: bool, arrival: Instant, now: Instant) -> Duration {
        if self.pipelined {
            return Duration::ZERO;
        }
        let until = |span: Duration| (arrival + span).saturating_duration_since(now);
        let next_due = self.interval().map(until);
        let wait = if keyframe {
            match (self.keyframe_latency.max().map(until), next_due) {
                (Some(measured), next) => measured.max(next.unwrap_or_default()),
                (None, _) => OUTPUT_WAIT_LIMIT,
            }
        } else {
            next_due.unwrap_or(OUTPUT_WAIT_LIMIT)
        };
        wait.min(OUTPUT_WAIT_LIMIT)
    }

    pub(crate) fn note_output(&mut self, pending: &Pending, phase: Phase, own: bool, now: Instant) {
        if pending.keyframe {
            self.keyframe_latency
                .push(now.saturating_duration_since(pending.queued_at));
        }
        if phase == Phase::AfterQueue && !own {
            self.late_in_a_row += 1;
            if self.late_in_a_row >= PIPELINE_EVIDENCE {
                self.pipelined = true;
            }
        } else {
            self.late_in_a_row = 0;
            self.pipelined = false;
        }
    }
}
