use std::time::Duration;

use super::Instant;

const SETTLE: f32 = 9.23;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    origin: f32,
    velocity: f32,
    target: f32,
    since: Option<Instant>,
    settle: Duration,
}

impl Spring {
    pub fn new(value: f32, settle: Duration) -> Self {
        Self {
            origin: value,
            velocity: 0.0,
            target: value,
            since: None,
            settle,
        }
    }

    pub fn set_settle(&mut self, settle: Duration) {
        self.settle = settle;
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn go(&mut self, target: f32, at: Instant) {
        if target == self.target {
            return;
        }
        let (origin, velocity) = self.state(at);
        *self = Self {
            origin,
            velocity,
            target,
            since: Some(at),
            settle: self.settle,
        };
    }

    pub fn value(&self, at: Instant) -> f32 {
        self.state(at).0
    }

    pub fn velocity(&self, at: Instant) -> f32 {
        self.state(at).1
    }

    pub fn is_animating(&self, at: Instant) -> bool {
        self.since
            .is_some_and(|since| at.saturating_duration_since(since) < self.settle)
    }

    fn state(&self, at: Instant) -> (f32, f32) {
        let Some(since) = self.since.filter(|_| self.is_animating(at)) else {
            return (self.target, 0.0);
        };
        let omega = SETTLE / self.settle.as_secs_f32();
        let t = at.saturating_duration_since(since).as_secs_f32();
        let distance = self.origin - self.target;
        let growth = self.velocity + omega * distance;
        let decay = (-omega * t).exp();
        (
            self.target + (distance + growth * t) * decay,
            (self.velocity - omega * growth * t) * decay,
        )
    }
}
