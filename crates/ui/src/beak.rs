use iced_core::{Background, Color, Point, Rectangle, Vector, renderer};

use crate::tokens::beak::{HALF_WIDTH, HEIGHT};

mod widget;

pub use widget::{WithBeak, with_beak};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beak {
    pub tip: Point,
    pub base: f32,
    pub half_width: f32,
}

impl Beak {
    pub fn points_up(&self) -> bool {
        self.base > self.tip.y
    }

    pub fn bounds(&self) -> Rectangle {
        Rectangle {
            x: self.tip.x - self.half_width,
            y: self.tip.y.min(self.base),
            width: 2.0 * self.half_width,
            height: (self.base - self.tip.y).abs(),
        }
    }
}

fn below(anchor: Rectangle, panel: Rectangle) -> bool {
    panel.center_y() >= anchor.center_y()
}

pub fn offset(anchor: Rectangle, panel: Rectangle) -> Vector {
    let (edge, step) = if below(anchor, panel) {
        (panel.y, HEIGHT)
    } else {
        (panel.y + panel.height, -HEIGHT)
    };
    let moved = edge + step;
    Vector::new(0.0, step + moved.round() - moved)
}

fn tip_x(wanted: f32, panel: Rectangle, corner: f32) -> f32 {
    let inset = corner + HALF_WIDTH;
    if panel.width > 2.0 * inset {
        wanted.clamp(panel.x + inset, panel.x + panel.width - inset)
    } else {
        panel.center_x()
    }
}

pub fn place(anchor: Rectangle, panel: Rectangle, corner: f32) -> Beak {
    let x = tip_x(anchor.center_x(), panel, corner);
    let (base, tip) = if below(anchor, panel) {
        (panel.y, panel.y - HEIGHT)
    } else {
        let bottom = panel.y + panel.height;
        (bottom, bottom + HEIGHT)
    };
    Beak {
        tip: Point::new(x, tip),
        base,
        half_width: HALF_WIDTH,
    }
}

pub fn draw(
    renderer: &mut impl iced_core::Renderer,
    beak: Beak,
    fill: Color,
    border: Color,
    width: f32,
) {
    let height = (beak.base - beak.tip.y).abs();
    if height <= 0.0 {
        return;
    }
    let up = beak.points_up();
    let slant = width * beak.half_width.hypot(height) / height;
    let mut quad = |x: f32, y: f32, w: f32, h: f32, color: Color| {
        if w > 0.0 && h > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x,
                        y,
                        width: w,
                        height: h,
                    },
                    ..renderer::Quad::default()
                },
                Background::Color(color),
            );
        }
    };
    let rows = height.ceil() as usize;
    let cx = beak.tip.x;
    for row in 0..rows {
        let from = row as f32;
        let to = (from + 1.0).min(height);
        let outer = beak.half_width * (from + to) / (2.0 * height);
        let inner = outer - slant;
        let y = if up {
            beak.tip.y + from
        } else {
            beak.tip.y - to
        };
        let h = to - from;
        if inner <= 0.0 {
            quad(cx - outer, y, 2.0 * outer, h, border);
            continue;
        }
        quad(cx - outer, y, outer - inner, h, border);
        quad(cx - inner, y, 2.0 * inner, h, fill);
        quad(cx + inner, y, outer - inner, h, border);
    }
    if fill.a >= 1.0 {
        let cover = beak.half_width - slant;
        let y = if up { beak.base } else { beak.base - width };
        quad(cx - cover, y, 2.0 * cover, width, fill);
    }
}
