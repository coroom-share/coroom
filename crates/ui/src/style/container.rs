use iced_core::{Background, Color};
use iced_widget::container;

use super::{Surface, Theme};
use crate::theme::{Rgb, Tone};

mod overlay;
mod plane;
mod seat;
mod signal;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ContainerClass {
    #[default]
    Transparent,
    Window,
    Sidebar,
    Headerbar,
    Card,
    CardAccent,
    Ticket,
    CodeCell {
        radius: f32,
    },
    Dialog,
    Banner(Tone),
    Badge(Tone),
    Toast,
    Scrim(f32),
    Overlay,
    Video,
    VideoCover(f32),
    VideoFocus,
    Code,
    Skeleton,
    DropTarget,
    Seat {
        background: Rgb,
        text: Rgb,
        side: f32,
    },
    SeatEmpty {
        side: f32,
        on: Surface,
    },
    SeatRing {
        tone: Tone,
        side: f32,
        gap: f32,
    },
    SeatLamp {
        tone: Tone,
        on: Surface,
    },
    AvatarRing(Tone),
    Dot(Tone),
    Keycap,
    Segmented,
    OverlayPill,
    OverlaySegmented,
    Counter,
    OverlayBadge(Tone),
    Step {
        done: bool,
    },
    BarSegment {
        alternate: bool,
    },
    CardLive {
        live: f32,
        glow: f32,
    },
    LiveTag {
        glow: f32,
    },
}

impl container::Catalog for Theme {
    type Class<'a> = ContainerClass;

    fn default<'a>() -> Self::Class<'a> {
        ContainerClass::Transparent
    }

    fn style(&self, class: &Self::Class<'_>) -> container::Style {
        let class = *class;
        self.plane_style(class)
            .or_else(|| self.signal_style(class))
            .or_else(|| self.overlay_style(class))
            .or_else(|| self.seat_style(class))
            .unwrap_or_default()
    }
}

fn fill(color: Color) -> Option<Background> {
    Some(Background::Color(color))
}
