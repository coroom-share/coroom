use super::*;

pub const STALL_CUE: Duration = Duration::from_millis(500);

impl State {
    pub(super) fn set_stalled(&mut self, stalled: bool, now: Instant) {
        if stalled == self.video_stalled {
            return;
        }
        self.video_stalled = stalled;
        self.stalled_at = stalled.then_some(now);
    }

    pub fn stall_shown(&self, now: Instant) -> bool {
        self.stalled_at
            .is_some_and(|at| now.saturating_duration_since(at) >= STALL_CUE)
    }

    pub(super) fn stall_deadline(&self) -> Option<Instant> {
        self.stalled_at.map(|at| at + STALL_CUE)
    }
}
