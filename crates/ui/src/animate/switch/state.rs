use std::cell::Cell;

use crate::motion::{Instant, Motion, Spring};

const STRETCH_PER_SPEED: f32 = 0.04;
const MAX_STRETCH: f32 = 0.35;

#[derive(Debug)]
pub(super) struct SwitchState {
    pub(super) spring: Spring,
    pub(super) now: Option<Instant>,
    pub(super) hovered: bool,
    pub(super) motion: Cell<Motion>,
}

impl SwitchState {
    pub(super) fn position(&self) -> f32 {
        match self.now {
            Some(now) => self.spring.value(now).clamp(0.0, 1.0),
            None => self.spring.target(),
        }
    }

    pub(super) fn stretch(&self) -> f32 {
        let Some(now) = self.now else {
            return 0.0;
        };
        (self.spring.velocity(now).abs() * STRETCH_PER_SPEED).min(MAX_STRETCH)
    }
}
