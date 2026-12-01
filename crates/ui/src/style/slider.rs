use iced_core::{Background, Color};
use iced_widget::slider;

use super::{Theme, outline};
use crate::tokens::radius;

pub const OVERLAY_TRACK: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SliderClass {
    #[default]
    Accent,
    Overlay,
    AccentMuted,
    OverlayMuted,
}

impl SliderClass {
    pub fn muted(self, muted: bool) -> Self {
        match (self, muted) {
            (SliderClass::Accent | SliderClass::AccentMuted, true) => SliderClass::AccentMuted,
            (SliderClass::Overlay | SliderClass::OverlayMuted, true) => SliderClass::OverlayMuted,
            (SliderClass::Accent | SliderClass::AccentMuted, false) => SliderClass::Accent,
            (SliderClass::Overlay | SliderClass::OverlayMuted, false) => SliderClass::Overlay,
        }
    }
}

impl slider::Catalog for Theme {
    type Class<'a> = SliderClass;

    fn default<'a>() -> Self::Class<'a> {
        SliderClass::Accent
    }

    fn style(&self, class: &Self::Class<'_>, status: slider::Status) -> slider::Style {
        let p = &self.palette;
        let touched = status != slider::Status::Active;
        let accent = if touched {
            p.accent_bg_hover
        } else {
            p.accent_bg
        };
        let (filled, empty, handle, ring) = match *class {
            SliderClass::Accent => (accent.color(), p.outline.color(), p.focus, p.text),
            SliderClass::AccentMuted => (
                p.text_secondary.color(),
                p.outline.color(),
                p.text_secondary,
                p.text,
            ),
            SliderClass::Overlay => (
                accent.color(),
                p.overlay_text.alpha(OVERLAY_TRACK),
                p.overlay_text,
                p.focus,
            ),
            SliderClass::OverlayMuted => (
                p.overlay_text_secondary.color(),
                p.overlay_text.alpha(OVERLAY_TRACK),
                p.overlay_text,
                p.focus,
            ),
        };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (Background::Color(filled), Background::Color(empty)),
                width: 4.0,
                border: outline(Color::TRANSPARENT, 0.0, radius::PILL),
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 9.0 },
                background: Background::Color(handle.color()),
                border_width: if touched { 2.0 } else { 0.0 },
                border_color: if touched {
                    ring.color()
                } else {
                    Color::TRANSPARENT
                },
            },
        }
    }
}
