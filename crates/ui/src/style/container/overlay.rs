use iced_core::Color;
use iced_widget::container::Style;

use super::{ContainerClass, fill};
use crate::style::{Theme, outline};
use crate::tokens::radius;

impl Theme {
    pub(super) fn overlay_style(&self, class: ContainerClass) -> Option<Style> {
        let p = &self.palette;
        let none = Style::default();
        Some(match class {
            ContainerClass::Toast => Style {
                background: fill(p.overlay.alpha(0.96)),
                text_color: Some(p.overlay_text.color()),
                border: outline(Color::TRANSPARENT, 0.0, radius::CARD),
                shadow: self.shadow(16.0, 4.0, 0.25, 0.5),
                snap: true,
            },
            ContainerClass::Scrim(shown) => Style {
                background: fill(p.scrim.alpha(p.scrim_alpha * shown.clamp(0.0, 1.0))),
                ..none
            },
            ContainerClass::Overlay => Style {
                background: fill(p.overlay.alpha(p.overlay_alpha)),
                text_color: Some(p.overlay_text.color()),
                border: outline(p.overlay_text.alpha(0.08), 1.0, radius::CARD),
                ..none
            },
            ContainerClass::Video => Style {
                background: fill(p.video_backdrop.color()),
                text_color: Some(p.overlay_text.color()),
                ..none
            },
            ContainerClass::VideoCover(left) => Style {
                background: fill(p.video_backdrop.alpha(left.clamp(0.0, 1.0))),
                ..none
            },
            ContainerClass::VideoFocus => Style {
                border: outline(p.accent_bg.color(), 2.0, 0.0),
                ..none
            },
            ContainerClass::OverlayPill => Style {
                background: fill(p.overlay.alpha(p.overlay_alpha)),
                text_color: Some(p.overlay_text.color()),
                border: outline(p.overlay_text.alpha(0.08), 1.0, radius::PILL),
                ..none
            },
            ContainerClass::OverlaySegmented => Style {
                background: fill(p.overlay_text.alpha(0.10)),
                border: outline(Color::TRANSPARENT, 0.0, radius::CONTROL),
                ..none
            },
            ContainerClass::OverlayBadge(tone) => Style {
                background: fill(self.tone(tone).solid.alpha(0.22)),
                text_color: Some(p.overlay_text.color()),
                border: outline(Color::TRANSPARENT, 0.0, radius::PILL),
                ..none
            },
            _ => return None,
        })
    }
}
