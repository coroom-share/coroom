use iced_core::{Background, Color};
use iced_widget::{checkbox, toggler};

use super::{Theme, outline};
use crate::theme::{AA_LARGE, Mode, contrast, ensure_contrast};

impl toggler::Catalog for Theme {
    type Class<'a> = ();

    fn default<'a>() -> Self::Class<'a> {}

    fn style(&self, _class: &Self::Class<'_>, status: toggler::Status) -> toggler::Style {
        let p = &self.palette;
        let (on, hovered, disabled) = match status {
            toggler::Status::Active { is_toggled } => (is_toggled, false, false),
            toggler::Status::Hovered { is_toggled } => (is_toggled, true, false),
            toggler::Status::Disabled { is_toggled } => (is_toggled, false, true),
        };
        let light = match p.mode {
            Mode::Light => p.card,
            Mode::Dark => p.text,
        };
        let knob = if disabled && on {
            ensure_contrast(p.text_disabled, p.highlight, AA_LARGE)
        } else if disabled {
            p.text_disabled
        } else if on && contrast(light, p.accent_bg) < AA_LARGE {
            p.on_accent
        } else {
            light
        };
        let track = match (on, hovered, disabled) {
            (true, _, true) => p.highlight.color(),
            (false, _, true) => Color::TRANSPARENT,
            (true, true, _) => p.accent_bg_hover.color(),
            (true, false, _) => p.accent_bg.color(),
            (false, true, _) => p.outline.mix(p.text, 0.18).color(),
            (false, false, _) => p.outline.color(),
        };
        toggler::Style {
            background: Background::Color(track),
            background_border_width: if disabled { 1.5 } else { 0.0 },
            background_border_color: if disabled {
                p.outline.color()
            } else {
                Color::TRANSPARENT
            },
            foreground: Background::Color(knob.color()),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: Some(if disabled { p.text_disabled } else { p.text }.color()),
            border_radius: None,
            padding_ratio: 0.12,
        }
    }
}

impl checkbox::Catalog for Theme {
    type Class<'a> = ();

    fn default<'a>() -> Self::Class<'a> {}

    fn style(&self, _class: &Self::Class<'_>, status: checkbox::Status) -> checkbox::Style {
        let p = &self.palette;
        let (checked, hovered, disabled) = match status {
            checkbox::Status::Active { is_checked } => (is_checked, false, false),
            checkbox::Status::Hovered { is_checked } => (is_checked, true, false),
            checkbox::Status::Disabled { is_checked } => (is_checked, false, true),
        };
        checkbox::Style {
            background: Background::Color(if checked {
                if hovered {
                    p.accent_bg_hover
                } else {
                    p.accent_bg
                }
                .color()
            } else {
                p.card.color()
            }),
            icon_color: p.on_accent.color(),
            border: outline(
                if checked {
                    p.accent_bg
                } else {
                    p.text_secondary
                }
                .color(),
                if checked { 0.0 } else { 2.0 },
                6.0,
            ),
            text_color: Some(if disabled { p.text_disabled } else { p.text }.color()),
        }
    }
}
