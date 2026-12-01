use iced_core::{Background, Color, Shadow};
use iced_widget::button::{Status, Style};

use crate::style::{Theme, outline};
use crate::theme::{Rgb, button_background};
use crate::tokens::radius;

impl Theme {
    pub(super) fn card_button(&self, status: Status) -> Style {
        let p = &self.palette;
        let (hovered, pressed) = (status == Status::Hovered, status == Status::Pressed);
        Style {
            background: Some(Background::Color(if pressed {
                p.highlight.color()
            } else if hovered {
                p.card_hover.color()
            } else {
                p.card.color()
            })),
            text_color: if status == Status::Disabled {
                p.text_disabled.color()
            } else {
                p.text.color()
            },
            border: outline(
                if hovered || pressed {
                    p.border_strong.color()
                } else {
                    p.border.color()
                },
                1.0,
                radius::CARD,
            ),
            shadow: Shadow::default(),
            snap: true,
        }
    }

    pub(super) fn swatch_button(&self, color: Rgb, selected: bool, status: Status) -> Style {
        let p = &self.palette;
        Style {
            background: Some(Background::Color(color.color())),
            text_color: button_background(color).text.color(),
            border: outline(
                if selected {
                    p.focus.color()
                } else if status == Status::Hovered {
                    p.border.color()
                } else {
                    Color::TRANSPARENT
                },
                if selected { 3.0 } else { 2.0 },
                radius::PILL,
            ),
            shadow: Shadow::default(),
            snap: true,
        }
    }

    pub(super) fn choice_button(&self, selected: bool, status: Status) -> Style {
        let p = &self.palette;
        let active = matches!(status, Status::Hovered | Status::Pressed);
        Style {
            background: Some(Background::Color(if selected {
                p.highlight.color()
            } else if active {
                p.card_hover.color()
            } else {
                p.card.color()
            })),
            text_color: p.text.color(),
            border: outline(
                if selected {
                    p.focus.color()
                } else if active {
                    p.border_strong.color()
                } else {
                    p.border.color()
                },
                2.0,
                radius::CARD,
            ),
            shadow: Shadow::default(),
            snap: true,
        }
    }

    pub(super) fn segment_button(&self, selected: bool, status: Status) -> Style {
        let p = &self.palette;
        Style {
            background: Some(Background::Color(
                if status == Status::Hovered && !selected {
                    p.state.alpha(p.hover_alpha)
                } else {
                    Color::TRANSPARENT
                },
            )),
            text_color: p.text.color(),
            border: outline(Color::TRANSPARENT, 0.0, radius::CONTROL - 2.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }

    pub(super) fn segment_thumb(&self) -> Style {
        let p = &self.palette;
        Style {
            background: Some(Background::Color(p.highlight.color())),
            text_color: p.text.color(),
            border: outline(p.focus.color(), 1.0, radius::CONTROL - 2.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}
