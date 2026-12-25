use iced_core::Rectangle;

use super::*;

const WIDE: f32 = 232.0;

const TALL: f32 = 150.0;

const TALL_MAX: f32 = 300.0;

const SHORT_MIN: f32 = 64.0;

const DENSITY: f32 = 2.0;

pub const VIEWER_BAR: f32 = 64.0;

const VIEWER_SIDE: f32 = space::S + size::CONTROL + space::XS;

pub const VIEWER_BOTTOM: f32 = 28.0;

const ENLARGE_MAX: f32 = 2.0;

pub const UPLOAD_AT_ONCE: usize = 2 * 1024 * 1024;

const OWN_SIZE_WITHIN: f32 = 2.0;

fn sides(width: u16, height: u16) -> (f32, f32) {
    (f32::from(width.max(1)), f32::from(height.max(1)))
}

pub fn thumb_size(width: u16, height: u16) -> Size {
    let (width, height) = sides(width, height);
    let shown = width.min(if height > width { TALL } else { WIDE });
    let tall = (height * shown / width).clamp(SHORT_MIN, TALL_MAX);
    Size::new(shown.max(SHORT_MIN), tall.round())
}

pub fn whole_in(width: u16, height: u16, shown: Size) -> Option<Size> {
    let (width, height) = sides(width, height);
    let wide = width.min(shown.width);
    let thin = wide < SHORT_MIN || height * wide / width < SHORT_MIN;
    let scale = (wide / width).min(shown.height / height);
    let side = |length: f32| (length * scale).round().max(1.0);
    thin.then(|| Size::new(side(width), side(height)))
}

pub fn thumb_side(width: u16, height: u16) -> u32 {
    let shown = thumb_size(width, height);
    let whole = whole_in(width, height, shown);
    let (width, height) = sides(width, height);
    let scale = match whole {
        Some(whole) => whole.width.max(whole.height) / width.max(height),
        None => (shown.width / width).max(shown.height / height),
    };
    let at_once = (UPLOAD_AT_ONCE as f32 / (4.0 * width * height)).sqrt() * 0.99;
    side_within(width, height, (scale * DENSITY).min(at_once))
}

pub fn exact_part(width: u32, height: u32, shown: Size) -> Option<Rectangle<u32>> {
    let (wide, tall) = (
        (shown.width * DENSITY) as u32,
        (shown.height * DENSITY) as u32,
    );
    (width >= wide && height >= tall).then(|| Rectangle {
        x: (width - wide) / 2,
        y: (height - tall) / 2,
        width: wide,
        height: tall,
    })
}

pub fn viewer_stage(window: Size) -> Size {
    Size::new(
        (window.width - 2.0 * VIEWER_SIDE).max(1.0),
        (window.height - VIEWER_BAR - VIEWER_BOTTOM).max(1.0),
    )
}

pub fn fitted(width: u16, height: u16, stage: Size) -> Size {
    let (width, height) = sides(width, height);
    let scale = (stage.width / width)
        .min(stage.height / height)
        .min(ENLARGE_MAX);
    let side = |length: f32| (length * scale).round().max(1.0);
    Size::new(side(width), side(height))
}

pub fn viewer_side(width: u16, height: u16, stage: Size, density: f32) -> u32 {
    let shown = fitted(width, height, stage);
    let (width, height) = sides(width, height);
    let scale = shown.width.max(shown.height) / width.max(height);
    side_within(width, height, scale * density)
}

pub fn own_size(
    width: u32,
    height: u32,
    shown: Size,
    density: f32,
) -> Option<(Rectangle<u32>, Size)> {
    let part = Rectangle::with_size(Size::new(width & !1, height & !1));
    let own = Size::new(part.width as f32 / density, part.height as f32 / density);
    let near = |a: f32, b: f32| (a - b).abs() <= OWN_SIZE_WITHIN;
    let fits = near(own.width, shown.width) && near(own.height, shown.height);
    (fits && part.width > 0 && part.height > 0).then_some((part, own))
}

fn side_within(width: f32, height: f32, scale: f32) -> u32 {
    (width.max(height) * scale.min(1.0)).ceil() as u32
}
