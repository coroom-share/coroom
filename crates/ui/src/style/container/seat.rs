use iced_core::Color;
use iced_core::border::Border;
use iced_widget::container::Style;

use super::{ContainerClass, fill};
use crate::style::{Surface, Theme, outline, seat_radius, seat_ring_radius};
use crate::tokens::{radius, seat};

impl Theme {
    pub(super) fn seat_style(&self, class: ContainerClass) -> Option<Style> {
        let p = &self.palette;
        let none = Style::default();
        Some(match class {
            ContainerClass::Seat {
                background,
                text,
                side,
            } => Style {
                background: fill(background.color()),
                text_color: Some(text.color()),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: seat_radius(side),
                },
                ..none
            },
            ContainerClass::SeatEmpty { side, on } => {
                let (line, number) = match on {
                    Surface::Overlay => (p.overlay_text.alpha(0.42), p.overlay_text_secondary),
                    _ => (p.border_strong.color(), p.text_secondary),
                };
                Style {
                    text_color: Some(number.color()),
                    border: Border {
                        color: line,
                        width: seat::OUTLINE,
                        radius: seat_radius(side),
                    },
                    ..none
                }
            }
            ContainerClass::SeatRing { tone, side, gap } => Style {
                border: Border {
                    color: self.tone(tone).solid.color(),
                    width: 2.0,
                    radius: seat_ring_radius(side, gap),
                },
                ..none
            },
            ContainerClass::SeatLamp { tone, on } => Style {
                background: fill(self.tone(tone).solid.color()),
                border: outline(self.surface(on), seat::LAMP_GAP, radius::PILL),
                ..none
            },
            _ => return None,
        })
    }
}
