use std::cell::Cell;

use iced_widget::button::Status;

use crate::motion::{Instant, Motion, Token};

#[derive(Debug, Clone)]
pub(super) struct State {
    pub(super) status: Status,
    pub(super) from: Status,
    since: Option<Instant>,
    pub(super) now: Option<Instant>,
    pub(super) held: bool,
    pub(super) motion: Cell<Motion>,
}

impl State {
    pub(super) fn new(enabled: bool) -> Self {
        let status = if enabled {
            Status::Active
        } else {
            Status::Disabled
        };
        Self {
            status,
            from: status,
            since: None,
            now: None,
            held: false,
            motion: Cell::new(Motion::FULL),
        }
    }

    fn token(&self) -> Token {
        match (self.from, self.status) {
            (_, Status::Pressed) => Token::Press,
            (Status::Pressed, _) => Token::Quick,
            _ => Token::Hover,
        }
    }

    pub(super) fn progress(&self) -> f32 {
        let (Some(since), Some(now)) = (self.since, self.now) else {
            return 1.0;
        };
        let token = self.token();
        let duration = self.motion.get().duration(token);
        if duration.is_zero() {
            return 1.0;
        }
        let t = (now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32())
            .clamp(0.0, 1.0);
        if t >= 1.0 {
            1.0
        } else {
            token.easing().value(t)
        }
    }

    pub(super) fn blend(&self, status: Status, progress: f32) -> f32 {
        let weight = |current| f32::from(u8::from(current == status));
        weight(self.from) + (weight(self.status) - weight(self.from)) * progress
    }

    pub(super) fn set(&mut self, status: Status) {
        if status != self.status {
            self.from = self.status;
            self.status = status;
            self.since = Some(Instant::now());
        }
    }
}
