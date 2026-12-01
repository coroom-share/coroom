use iced_core::widget::text as core_text;
use iced_core::{Background, Color};
use iced_widget::text_input;

use super::{Theme, outline};
use crate::theme::{Rgb, Tone};
use crate::tokens::radius;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum TextClass {
    #[default]
    Inherit,
    Primary,
    Secondary,
    Disabled,
    Accent,
    Tone(Tone),
    Overlay,
    OverlaySecondary,
    Custom(Color),
}

impl core_text::Catalog for Theme {
    type Class<'a> = TextClass;

    fn default<'a>() -> Self::Class<'a> {
        TextClass::Inherit
    }

    fn style(&self, class: &Self::Class<'_>) -> core_text::Style {
        let p = &self.palette;
        let color = match *class {
            TextClass::Inherit => None,
            TextClass::Primary => Some(p.text),
            TextClass::Secondary => Some(p.text_secondary),
            TextClass::Disabled => Some(p.text_disabled),
            TextClass::Accent => Some(p.accent_text),
            TextClass::Tone(tone) => Some(self.tone(tone).text),
            TextClass::Overlay => Some(p.overlay_text),
            TextClass::OverlaySecondary => Some(p.overlay_text_secondary),
            TextClass::Custom(color) => {
                return core_text::Style { color: Some(color) };
            }
        };
        core_text::Style {
            color: color.map(Rgb::color),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputClass {
    #[default]
    Normal,
    Invalid,
}

impl text_input::Catalog for Theme {
    type Class<'a> = InputClass;

    fn default<'a>() -> Self::Class<'a> {
        InputClass::Normal
    }

    fn style(&self, class: &Self::Class<'_>, status: text_input::Status) -> text_input::Style {
        let p = &self.palette;
        let disabled = status == text_input::Status::Disabled;
        let border = match (class, status) {
            (InputClass::Invalid, _) => outline(p.error.solid.color(), 2.0, radius::CONTROL),
            (_, text_input::Status::Focused { .. }) => {
                outline(p.focus.color(), 2.0, radius::CONTROL)
            }
            (_, text_input::Status::Hovered) => {
                outline(p.text_secondary.color(), 1.0, radius::CONTROL)
            }
            _ => outline(p.outline.color(), 1.0, radius::CONTROL),
        };
        text_input::Style {
            background: Background::Color(if disabled { p.button } else { p.card }.color()),
            border,
            icon: p.text_secondary.color(),
            placeholder: if disabled {
                Color::TRANSPARENT
            } else {
                p.placeholder.color()
            },
            value: if disabled { p.text_disabled } else { p.text }.color(),
            selection: p.accent_bg.alpha(0.35),
        }
    }
}
