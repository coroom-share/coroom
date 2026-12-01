use std::time::Duration;

use super::{Animation, EXIT_EASING, Float, Spring, Token, token};

const REDUCED_FADE: Duration = token::QUICK;

const MAX_FACTOR: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    reduced: bool,
    factor: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self::FULL
    }
}

impl Motion {
    pub const FULL: Self = Self {
        reduced: false,
        factor: 1.0,
    };
    pub const REDUCED: Self = Self {
        reduced: true,
        factor: 1.0,
    };
    pub const OFF: Self = Self {
        reduced: false,
        factor: 0.0,
    };

    pub fn new(reduced: bool, factor: f32) -> Self {
        let factor = if factor.is_finite() && factor >= 0.0 {
            factor.min(MAX_FACTOR)
        } else {
            1.0
        };
        Self { reduced, factor }
    }

    pub fn is_reduced(self) -> bool {
        self.reduced
    }

    pub fn factor(self) -> f32 {
        self.factor
    }

    pub fn is_off(self) -> bool {
        self.factor == 0.0
    }

    pub fn with_reduced(self, reduced: bool) -> Self {
        Self::new(reduced, self.factor)
    }

    pub fn with_factor(self, factor: f32) -> Self {
        Self::new(self.reduced, factor)
    }

    pub fn scale(self, duration: Duration) -> Duration {
        if self.factor == 1.0 {
            return duration;
        }
        let nanos = (duration.as_nanos() as f64 * f64::from(self.factor)).round();
        Duration::from_nanos(nanos as u64)
    }

    pub fn duration(self, token: Token) -> Duration {
        let duration = token.duration();
        self.scale(if self.reduced {
            duration.min(REDUCED_FADE)
        } else {
            duration
        })
    }

    pub fn exit_duration(self, token: Token) -> Duration {
        self.duration(token) * token::EXIT_PERCENT / 100
    }

    pub fn enter<T>(self, token: Token, state: T) -> Animation<T>
    where
        T: Clone + Copy + PartialEq + Float,
    {
        Animation::new(state)
            .duration(self.duration(token))
            .easing(token.easing())
    }

    pub fn exit<T>(self, token: Token, state: T) -> Animation<T>
    where
        T: Clone + Copy + PartialEq + Float,
    {
        Animation::new(state)
            .duration(self.exit_duration(token))
            .easing(EXIT_EASING)
    }

    pub fn stagger(self, index: usize) -> Duration {
        self.stagger_by(token::STAGGER, index)
    }

    pub fn stagger_by(self, step: Duration, index: usize) -> Duration {
        if self.reduced {
            return Duration::ZERO;
        }
        self.scale(step.saturating_mul(u32::try_from(index).unwrap_or(u32::MAX)))
    }

    pub fn slide(self, distance: f32) -> f32 {
        if self.reduced || self.is_off() {
            0.0
        } else {
            distance
        }
    }

    pub fn start_scale(self, from: f32) -> f32 {
        if self.reduced || self.is_off() {
            1.0
        } else {
            from
        }
    }

    pub fn press_scale(self) -> f32 {
        self.start_scale(token::PRESS_SCALE)
    }

    pub fn spring(self, token: Token, value: f32) -> Spring {
        Spring::new(value, self.spring_settle(token))
    }

    pub fn spring_settle(self, token: Token) -> Duration {
        if self.reduced {
            Duration::ZERO
        } else {
            self.duration(token)
        }
    }
}
