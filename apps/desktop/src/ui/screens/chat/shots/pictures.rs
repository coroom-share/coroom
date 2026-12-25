use std::sync::Arc;

use coroom_session::codec::picture::{Format, Picture, Preview};
use image::{Rgba, RgbaImage, imageops};

use crate::ui::screens::chat::{
    ChatImageFormat, ChatImageId, ChatPicture, ChatPreview, Ready, Still, thumb_side,
};

pub(crate) struct Sample {
    pub(crate) id: ChatImageId,
    pub(crate) image: RgbaImage,
}

type Color = [u8; 3];

const SEA: Color = [0x7f, 0xb4, 0xb8];
const SHORE: Color = [0x5a, 0x8f, 0x97];
const SAND: Color = [0xe8, 0xd5, 0xaa];
const ROUTE: Color = [0xc2, 0x3b, 0x2e];
const TREE: Color = [0x6f, 0x8f, 0x4e];
const PEAK: Color = [0x7a, 0x60, 0x38];
const WOOD: Color = [0x6a, 0x3f, 0x24];
const PLANK: Color = [0x4d, 0x2c, 0x18];
const CARTON: Color = [0xef, 0xe3, 0xc6];
const CRUST: Color = [0xc9, 0x80, 0x3a];
const CHEESE: Color = [0xf6, 0xc4, 0x53];
const TOMATO: Color = [0xc8, 0x37, 0x2d];

fn paint(width: u32, height: u32, color: impl Fn(f32, f32) -> Color) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        let unit = |value: u32| (value as f32 + 0.5) / width as f32;
        let [r, g, b] = color(unit(x), unit(y));
        Rgba([r, g, b, 255])
    })
}

fn within(x: f32, y: f32, (cx, cy): (f32, f32), radius: f32) -> bool {
    (x - cx).hypot(y - cy) < radius
}

fn map_color(x: f32, y: f32) -> Color {
    let shore = 0.17 + 0.06 * (x * 7.0 + 0.6).sin();
    let route = 0.56 - 0.34 * x + 0.045 * (x * 11.0).sin();
    let dashed = (x * 26.0).fract() < 0.62;
    let (dx, dy) = ((x - 0.88).abs(), (y - 0.235).abs());
    let tree = [(0.16, 0.43), (0.21, 0.37), (0.24, 0.45), (0.12, 0.48)]
        .iter()
        .any(|&(cx, top)| (0.0..0.06).contains(&(y - top)) && (x - cx).abs() < (y - top) * 0.45);
    let peak = [(0.53, 0.29), (0.61, 0.27), (0.75, 0.41), (0.83, 0.39)]
        .iter()
        .any(|&(cx, top)| {
            (0.0..0.1).contains(&(y - top)) && ((x - cx).abs() - (y - top) * 0.5).abs() < 0.004
        });
    match () {
        () if dx < 0.03 && (dx - dy).abs() < 0.009 => ROUTE,
        () if within(x, y, (0.2, route_start()), 0.018) => ROUTE,
        () if (0.2..0.88).contains(&x) && dashed && (y - route).abs() < 0.006 => ROUTE,
        () if tree => TREE,
        () if peak => PEAK,
        () if (y - shore).abs() < 0.004 => SHORE,
        () if y < shore => SEA,
        () => SAND,
    }
}

fn route_start() -> f32 {
    0.56 - 0.34 * 0.2 + 0.045 * 2.2_f32.sin()
}

fn meal_color(x: f32, y: f32) -> Color {
    let center = (0.5, 0.67);
    let slices = [
        (0.36, 0.55),
        (0.3, 0.72),
        (0.42, 0.85),
        (0.6, 0.85),
        (0.69, 0.7),
        (0.6, 0.52),
        (0.48, 0.68),
    ];
    match () {
        () if slices.iter().any(|&at| within(x, y, at, 0.045)) => TOMATO,
        () if within(x, y, center, 0.3) => CHEESE,
        () if within(x, y, center, 0.35) => CRUST,
        () if (0.08..0.92).contains(&x) && (0.24..1.1).contains(&y) => CARTON,
        () if (y * 4.2).fract() < 0.02 => PLANK,
        () => WOOD,
    }
}

impl Sample {
    pub(crate) fn map(id: u8) -> Self {
        Self {
            id: ChatImageId([id; 16]),
            image: paint(840, 560, map_color),
        }
    }

    pub(crate) fn meal(id: u8) -> Self {
        Self {
            id: ChatImageId([id; 16]),
            image: paint(450, 600, meal_color),
        }
    }

    fn size(&self) -> (u16, u16) {
        (self.image.width() as u16, self.image.height() as u16)
    }

    fn preview(&self) -> RgbaImage {
        let (width, height) = self.image.dimensions();
        let scale = 16.0 / width.max(height) as f32;
        let side = |value: u32| ((value as f32 * scale).round() as u32).max(1);
        imageops::thumbnail(&self.image, side(width), side(height))
    }

    pub(crate) fn still(&self) -> Still {
        let (width, height) = self.size();
        let side = thumb_side(width, height);
        let longest = u32::from(width.max(height));
        let small = imageops::thumbnail(
            &self.image,
            u32::from(width) * side / longest,
            u32::from(height) * side / longest,
        );
        Still::thumb(small.width(), small.height(), small.into_raw())
    }

    pub(crate) fn large(&self) -> Still {
        let (width, height) = self.image.dimensions();
        Still::from_rgba(width, height, self.image.clone().into_raw())
    }

    pub(crate) fn picture(&self, format: ChatImageFormat) -> ChatPicture {
        let (width, height) = self.size();
        let preview = self.preview();
        ChatPicture {
            id: self.id,
            format,
            width,
            height,
            bytes: 480_000,
            preview: ChatPreview {
                width: preview.width() as u8,
                height: preview.height() as u8,
                rgb: rgb(&preview),
            },
        }
    }

    pub(crate) fn ready(&self, format: Format) -> Arc<Ready> {
        let (width, height) = self.size();
        let preview = self.preview();
        Arc::new(Ready {
            picture: Arc::new(Picture {
                format,
                width,
                height,
                bytes: Vec::new(),
                preview: Preview {
                    width: preview.width() as u8,
                    height: preview.height() as u8,
                    rgb: rgb(&preview),
                },
            }),
            still: self.still(),
        })
    }
}

fn rgb(image: &RgbaImage) -> Vec<u8> {
    image
        .pixels()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect()
}
