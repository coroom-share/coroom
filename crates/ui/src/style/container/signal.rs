use iced_core::{Color, Shadow, Vector};
use iced_widget::container::Style;

use super::{ContainerClass, fill};
use crate::style::{Theme, mix, outline};
use crate::theme::{AA, ensure_contrast};
use crate::tokens::radius;

impl Theme {
    pub(super) fn signal_style(&self, class: ContainerClass) -> Option<Style> {
        let p = &self.palette;
        let none = Style::default();
        Some(match class {
            ContainerClass::Banner(tone) => {
                let tone = self.tone(tone);
                Style {
                    background: fill(tone.soft.color()),
                    text_color: Some(tone.on_soft.color()),
                    border: outline(tone.solid.alpha(0.35), 1.0, radius::CARD),
                    ..none
                }
            }
            ContainerClass::Badge(tone) => {
                let tone = self.tone(tone);
                Style {
                    background: fill(tone.soft.color()),
                    text_color: Some(tone.on_soft.color()),
                    border: outline(Color::TRANSPARENT, 0.0, radius::PILL),
                    ..none
                }
            }
            ContainerClass::AvatarRing(tone) => Style {
                border: outline(self.tone(tone).solid.color(), 2.0, radius::PILL),
                ..none
            },
            ContainerClass::Dot(tone) => Style {
                background: fill(self.tone(tone).solid.color()),
                border: outline(Color::TRANSPARENT, 0.0, radius::PILL),
                ..none
            },
            ContainerClass::Counter => Style {
                background: fill(p.accent_bg.color()),
                text_color: Some(p.on_accent.color()),
                border: outline(p.overlay.alpha(p.overlay_alpha), 2.0, radius::PILL),
                ..none
            },
            ContainerClass::Step { done } => Style {
                background: fill(if done {
                    p.success.solid.color()
                } else {
                    p.border.color()
                }),
                border: outline(Color::TRANSPARENT, 0.0, radius::PILL),
                ..none
            },
            ContainerClass::BarSegment { alternate } => Style {
                background: fill(p.accent_bg.alpha(if alternate { 0.62 } else { 0.95 })),
                border: outline(Color::TRANSPARENT, 0.0, 4.0),
                ..none
            },
            ContainerClass::CardLive { live, glow } => {
                let live = live.clamp(0.0, 1.0);
                let glow = glow.clamp(0.0, 1.0);
                Style {
                    background: fill(p.card.color()),
                    text_color: Some(p.text.color()),
                    border: outline(
                        mix(p.border.color(), p.live.solid.color(), live),
                        1.0 + 0.5 * live,
                        radius::CARD,
                    ),
                    shadow: Shadow {
                        color: p.live.solid.alpha(0.45 * glow),
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 18.0 * glow,
                    },
                    snap: true,
                }
            }
            ContainerClass::LiveTag { glow } => {
                let glow = glow.clamp(0.0, 1.0);
                let pilot = ensure_contrast(p.live.solid, p.on_destructive, AA);
                Style {
                    background: fill(pilot.color()),
                    text_color: Some(p.on_destructive.color()),
                    border: outline(Color::TRANSPARENT, 0.0, radius::PILL),
                    shadow: Shadow {
                        color: p.live.solid.alpha(0.5 * glow),
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 12.0 * glow,
                    },
                    snap: true,
                }
            }
            _ => return None,
        })
    }
}
