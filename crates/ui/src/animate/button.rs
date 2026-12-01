use iced_core::{Length, Padding};
use iced_widget::button::Button;

use super::Animated;
use crate::sound::Cue;
use crate::style::ButtonClass;
use crate::{Element, Renderer, Theme};

pub struct AnimatedButton<'a, M> {
    button: Button<'a, M, Theme, Renderer>,
    enabled: bool,
    press_scale: bool,
    lift: bool,
    cue: Option<Cue>,
}

impl<'a, M: Clone + 'a> AnimatedButton<'a, M> {
    pub fn new(button: Button<'a, M, Theme, Renderer>) -> Self {
        Self {
            button,
            enabled: false,
            press_scale: false,
            lift: ButtonClass::default().lifts(),
            cue: ButtonClass::default().cue(),
        }
    }

    pub fn on_press(self, message: M) -> Self {
        self.on_press_maybe(Some(message))
    }

    pub fn on_press_maybe(mut self, message: Option<M>) -> Self {
        self.enabled = message.is_some();
        self.button = self.button.on_press_maybe(message);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.button = self.button.width(width);
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.button = self.button.height(height);
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.button = self.button.padding(padding);
        self
    }

    pub fn class(mut self, class: ButtonClass) -> Self {
        self.button = self.button.class(class);
        self.lift = class.lifts();
        self.cue = class.cue();
        self
    }

    pub fn press_scale(mut self, press_scale: bool) -> Self {
        self.press_scale = press_scale;
        self
    }

    pub fn cue(mut self, cue: Option<Cue>) -> Self {
        self.cue = cue;
        self
    }
}

impl<'a, M: Clone + 'a> From<AnimatedButton<'a, M>> for Element<'a, M> {
    fn from(button: AnimatedButton<'a, M>) -> Self {
        Animated::new(button.button, button.enabled)
            .press_scale(button.press_scale)
            .lift(button.lift)
            .cue(button.cue)
            .into()
    }
}

pub fn button<'a, M: Clone + 'a>(content: impl Into<Element<'a, M>>) -> AnimatedButton<'a, M> {
    AnimatedButton::new(iced_widget::button(content))
}
