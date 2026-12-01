use std::collections::VecDeque;
use std::time::Instant;

use super::PENDING_LIMIT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pending {
    pub pts_us: u64,
    pub frame_id: u64,
    pub queued_at: Instant,
    pub keyframe: bool,
}

#[derive(Debug, Default)]
pub(crate) struct PtsBook {
    pending: VecDeque<Pending>,
}

impl PtsBook {
    pub(crate) fn push(&mut self, pending: Pending) {
        if self.pending.len() == PENDING_LIMIT {
            self.pending.pop_front();
        }
        self.pending.push_back(pending);
    }

    pub(crate) fn take(&mut self, pts_us: u64) -> Option<Pending> {
        while let Some(front) = self.pending.front() {
            if front.pts_us < pts_us {
                self.pending.pop_front();
            } else if front.pts_us == pts_us {
                return self.pending.pop_front();
            } else {
                return None;
            }
        }
        None
    }

    pub(crate) fn clear(&mut self) {
        self.pending.clear();
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.pending.len()
    }
}

pub(crate) fn next_pts(origin: Instant, arrival: Instant, last: Option<u64>) -> u64 {
    let elapsed =
        u64::try_from(arrival.saturating_duration_since(origin).as_micros()).unwrap_or(u64::MAX);
    match last {
        Some(last) => elapsed.max(last.saturating_add(1)),
        None => elapsed,
    }
}
