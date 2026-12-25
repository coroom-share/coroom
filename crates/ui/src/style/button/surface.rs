use iced_core::{Background, Color, Shadow};
use iced_widget::button::{Status, Style};

use super::{ButtonClass, mix_button};
use crate::style::{Theme, mix, outline};
use crate::theme::{Rgb, WHITE, graphic_on_all};
use crate::tokens::radius;

impl Theme {
    pub(super) fn button_surface(&self, class: ButtonClass, status: Status) -> Style {
        let p = &self.palette;
        let disabled = status == Status::Disabled;
        let hovered = status == Status::Hovered;
        let pressed = status == Status::Pressed;
        let base = Style {
            background: None,
            text_color: p.text.color(),
            border: outline(Color::TRANSPARENT, 0.0, radius::CONTROL),
            shadow: Shadow::default(),
            snap: true,
        };
        let text_or_disabled = |text: Rgb| {
            if disabled {
                p.text_disabled.color()
            } else {
                text.color()
            }
        };
        let filled = |bg: Rgb, hover: Rgb, text: Rgb| Style {
            background: Some(Background::Color(if disabled {
                p.button.color()
            } else if pressed || hovered {
                hover.color()
            } else {
                bg.color()
            })),
            text_color: text_or_disabled(text),
            ..base
        };
        let veil = (hovered || pressed).then(|| {
            Background::Color(p.state.alpha(if pressed {
                p.pressed_alpha
            } else {
                p.hover_alpha
            }))
        });
        let flat = |text: Rgb| Style {
            background: veil,
            text_color: text_or_disabled(text),
            ..base
        };
        match class {
            ButtonClass::Normal => {
                let bg = if pressed {
                    p.button_pressed
                } else {
                    p.button_hover
                };
                filled(p.button, bg, p.text)
            }
            ButtonClass::Primary => filled(p.accent_bg, p.accent_bg_hover, p.on_accent),
            ButtonClass::Destructive => {
                filled(p.destructive_bg, p.destructive_bg_hover, p.on_destructive)
            }
            ButtonClass::Flat => flat(p.text),
            ButtonClass::Link => flat(p.accent_text),
            ButtonClass::DestructiveFlat => flat(p.error.text),
            ButtonClass::DestructiveSoft => {
                let soft = p.error.soft.color();
                Style {
                    background: Some(Background::Color(if disabled {
                        p.button.color()
                    } else if pressed {
                        mix(soft, p.error.solid.color(), 0.3)
                    } else if hovered {
                        mix(soft, p.error.solid.color(), 0.15)
                    } else {
                        soft
                    })),
                    text_color: text_or_disabled(p.error.on_soft),
                    ..base
                }
            }
            ButtonClass::Nav { selected } => Style {
                background: if selected {
                    Some(Background::Color(p.selected.color()))
                } else {
                    veil
                },
                ..base
            },
            ButtonClass::Card => self.card_button(status),
            ButtonClass::Overlay { active } => Style {
                background: Some(Background::Color(if active {
                    p.accent_bg.color()
                } else if hovered || pressed {
                    p.overlay_text.alpha(0.18)
                } else {
                    Color::TRANSPARENT
                })),
                text_color: if active {
                    p.on_accent.color()
                } else {
                    p.overlay_text.color()
                },
                ..base
            },
            ButtonClass::OverlayChoice { selected, rule } => {
                let ink = graphic_on_all(
                    p.accent_bg,
                    &[
                        WHITE.mix(p.overlay, p.overlay_alpha),
                        p.video_backdrop.mix(p.overlay, p.overlay_alpha),
                    ],
                );
                Style {
                    background: Some(Background::Color(if selected {
                        ink.alpha(0.24)
                    } else if hovered || pressed {
                        p.overlay_text.alpha(0.18)
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: p.overlay_text.color(),
                    border: outline(
                        if selected {
                            ink.color()
                        } else {
                            Color::TRANSPARENT
                        },
                        rule,
                        radius::CONTROL,
                    ),
                    ..base
                }
            }
            ButtonClass::OverlayDisc => {
                let veil = if hovered || pressed { 0.18 } else { 0.0 };
                Style {
                    background: Some(Background::Color(
                        p.overlay.mix(p.overlay_text, veil).alpha(p.overlay_alpha),
                    )),
                    text_color: p.overlay_text.color(),
                    border: outline(Color::TRANSPARENT, 0.0, radius::PILL),
                    ..base
                }
            }
            ButtonClass::Swatch { color, selected } => self.swatch_button(color, selected, status),
            ButtonClass::Choice { selected } => self.choice_button(selected, status),
            ButtonClass::Segment { selected } => self.segment_button(selected, status),
            ButtonClass::SegmentThumb => self.segment_thumb(),
            ButtonClass::ChoiceLit { lit } => mix_button(
                self.button_surface(ButtonClass::Choice { selected: false }, status),
                self.button_surface(ButtonClass::Choice { selected: true }, status),
                lit.clamp(0.0, 1.0),
            ),
        }
    }
}
