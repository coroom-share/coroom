use std::cell::Cell;

use crate::motion::{Instant, Motion, Token};

#[derive(Debug, Default)]
pub(super) struct State {
    pub(super) armed: bool,
    pub(super) open: bool,
    pub(super) opened_at: Option<Instant>,
    pub(super) now: Option<Instant>,
    pub(super) motion: Cell<Motion>,
}

impl State {
    pub(super) fn opening(&self) -> f32 {
        let (Some(since), Some(now)) = (self.opened_at, self.now) else {
            return 1.0;
        };
        let motion = self.motion.get();
        let duration = motion.duration(Token::Panel);
        if motion.is_reduced() || duration.is_zero() {
            return 1.0;
        }
        let t = now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32();
        if t >= 1.0 {
            1.0
        } else {
            Token::Panel.easing().value(t.max(0.0))
        }
    }
}
