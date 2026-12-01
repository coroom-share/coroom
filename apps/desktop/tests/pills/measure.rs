use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

const OFF_BACKGROUND: u8 = 3;

const INK: f32 = 0.3;

type Rgba = [u8; 4];

fn diff(a: Rgba, b: Rgba) -> u8 {
    (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}

#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

impl Bounds {
    fn grow(bounds: Option<Bounds>, x: u32, y: u32) -> Option<Bounds> {
        Some(match bounds {
            None => Bounds {
                left: x,
                top: y,
                right: x,
                bottom: y,
            },
            Some(b) => Bounds {
                left: b.left.min(x),
                top: b.top.min(y),
                right: b.right.max(x),
                bottom: b.bottom.max(y),
            },
        })
    }
}

#[derive(Debug)]
pub struct Margins {
    pub left: i64,
    pub right: i64,
    pub top: i64,
    pub bottom: i64,
    pub pill: Bounds,
    pub ink: Bounds,
}

pub fn measure(width: u32, height: u32, rgba: &[u8], edge: u32) -> Margins {
    let at = |x: u32, y: u32| -> Rgba {
        let i = ((y * width + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };
    let background = at(0, 0);
    let inside = |x: u32, y: u32| diff(at(x, y), background) > OFF_BACKGROUND;
    let mut pill = None;
    for y in 0..height {
        for x in 0..width {
            if inside(x, y) {
                pill = Bounds::grow(pill, x, y);
            }
        }
    }
    let pill = pill.expect("there is a pill on the canvas");
    let interior = |x: u32, y: u32| {
        let (x0, y0) = (x.saturating_sub(edge), y.saturating_sub(edge));
        let (x1, y1) = ((x + edge).min(width - 1), (y + edge).min(height - 1));
        x >= edge
            && y >= edge
            && x + edge < width
            && y + edge < height
            && (y0..=y1).all(|yy| (x0..=x1).all(|xx| inside(xx, yy)))
    };
    let mut counts = std::collections::HashMap::<Rgba, usize>::new();
    let mut cells = Vec::new();
    for y in pill.top..=pill.bottom {
        for x in pill.left..=pill.right {
            if interior(x, y) {
                *counts.entry(at(x, y)).or_default() += 1;
                cells.push((x, y));
            }
        }
    }
    let fill = counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(color, _)| color)
        .expect("the pill has an interior");
    let strongest = cells
        .iter()
        .map(|&(x, y)| diff(at(x, y), fill))
        .max()
        .unwrap_or(0);
    let mut ink = None;
    for (x, y) in cells {
        if f32::from(diff(at(x, y), fill)) > INK * f32::from(strongest) {
            ink = Bounds::grow(ink, x, y);
        }
    }
    let ink = ink.expect("the pill has something inside");
    Margins {
        left: i64::from(ink.left) - i64::from(pill.left),
        right: i64::from(pill.right) - i64::from(ink.right),
        top: i64::from(ink.top) - i64::from(pill.top),
        bottom: i64::from(pill.bottom) - i64::from(ink.bottom),
        pill,
        ink,
    }
}

pub fn write_png(name: &str, width: u32, height: u32, rgba: &[u8]) {
    let Some(dir) = std::env::var_os("COROOM_SHOTS_DIR").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).expect("shots directory");
    let file = File::create(dir.join(format!("pill-{name}.png"))).expect("file");
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("PNG header");
    writer.write_image_data(rgba).expect("PNG data");
}
