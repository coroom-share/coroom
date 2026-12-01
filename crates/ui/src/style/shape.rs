use iced_core::border::Radius;

use crate::tokens::seat;

pub fn seat_radius(side: f32) -> Radius {
    let (back, base) = seat::radii(side);
    Radius {
        top_left: back,
        top_right: back,
        bottom_right: base,
        bottom_left: base,
    }
}

pub fn image_radius(radius: Radius) -> Radius {
    Radius {
        top_left: radius.bottom_right,
        top_right: radius.bottom_left,
        bottom_right: radius.top_left,
        bottom_left: radius.top_right,
    }
}

pub fn seat_ring_radius(side: f32, gap: f32) -> Radius {
    let inner = seat_radius(side);
    Radius {
        top_left: inner.top_left + gap,
        top_right: inner.top_right + gap,
        bottom_right: inner.bottom_right + gap,
        bottom_left: inner.bottom_left + gap,
    }
}
