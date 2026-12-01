use std::time::Duration;

use super::{Animation, EXIT_EASING, Instant, Motion, Token};

#[derive(Debug, Clone)]
pub struct Reveal {
    animation: Animation<bool>,
    motion: Motion,
    token: Token,
    delay: Duration,
}

impl Reveal {
    pub fn new(motion: Motion, token: Token, shown: bool) -> Self {
        Self {
            animation: motion.enter(token, shown),
            motion,
            token,
            delay: Duration::ZERO,
        }
    }

    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn set_motion(&mut self, motion: Motion) {
        self.motion = motion;
    }

    pub fn motion(&self) -> Motion {
        self.motion
    }

    pub fn is_shown(&self) -> bool {
        self.animation.value()
    }

    pub fn show(&mut self, at: Instant) {
        self.set(true, at);
    }

    pub fn hide(&mut self, at: Instant) {
        self.set(false, at);
    }

    pub fn set(&mut self, shown: bool, at: Instant) {
        if shown == self.animation.value() {
            return;
        }
        self.animation.go_mut(shown, at);
        let (duration, easing, delay) = if shown {
            (
                self.motion.duration(self.token),
                self.token.easing(),
                self.delay,
            )
        } else {
            (
                self.motion.exit_duration(self.token),
                EXIT_EASING,
                Duration::ZERO,
            )
        };
        self.animation = self
            .animation
            .clone()
            .duration(duration)
            .easing(easing)
            .delay(delay);
    }

    pub fn progress(&self, at: Instant) -> f32 {
        self.animation.interpolate(0.0, 1.0, at)
    }

    pub fn offset(&self, at: Instant, distance: f32) -> f32 {
        (1.0 - self.progress(at)) * self.motion.slide(distance)
    }

    pub fn scale(&self, at: Instant, from: f32) -> f32 {
        let from = self.motion.start_scale(from);
        from + (1.0 - from) * self.progress(at)
    }

    pub fn is_animating(&self, at: Instant) -> bool {
        self.animation.is_animating(at)
    }
}
