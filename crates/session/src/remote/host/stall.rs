use std::time::{Duration, Instant};

pub(crate) const CAPTURE_STALL: Duration = Duration::from_secs(10);

#[derive(Debug, Default)]
pub(super) struct CaptureStall {
    last: Option<(u64, Instant)>,
    warned: bool,
}

impl CaptureStall {
    pub(super) fn check(&mut self, captured: u64, sharing: bool, now: Instant) -> bool {
        match self.last {
            Some((count, since)) if count == captured && sharing => {
                if !self.warned && now.saturating_duration_since(since) >= CAPTURE_STALL {
                    self.warned = true;
                    return true;
                }
            }
            _ => {
                self.last = Some((captured, now));
                self.warned = false;
            }
        }
        false
    }
}
