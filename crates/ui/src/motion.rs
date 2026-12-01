mod preference;
mod reveal;
mod spring;

pub use iced_core::animation::{Animation, Easing, Float};
pub use iced_core::time::Instant;
pub use preference::Motion;
pub use reveal::Reveal;
pub use spring::Spring;

use std::time::Duration;

use crate::tokens::motion as token;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Token {
    Hover,
    Press,
    Quick,
    Panel,
    Screen,
    Moment,
}

impl Token {
    pub const fn duration(self) -> Duration {
        match self {
            Self::Hover => token::HOVER,
            Self::Press => token::PRESS,
            Self::Quick => token::QUICK,
            Self::Panel => token::PANEL,
            Self::Screen => token::SCREEN,
            Self::Moment => token::MOMENT,
        }
    }

    pub const fn easing(self) -> Easing {
        match self {
            Self::Hover => Easing::Linear,
            Self::Press | Self::Quick | Self::Panel | Self::Screen | Self::Moment => {
                Easing::EaseOutExpo
            }
        }
    }
}

pub const EXIT_EASING: Easing = Easing::EaseInOut;
