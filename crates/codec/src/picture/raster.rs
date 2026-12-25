use std::borrow::Cow;

use image::metadata::Orientation;
use image::{DynamicImage, ImageBuffer};

use super::scale::{Kernel, resize};
use super::{PictureError, Pixels};

#[derive(Debug, Clone)]
pub(super) struct Raster<'a> {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) alpha: bool,
    pub(super) data: Cow<'a, [u8]>,
}

const GREY: u32 = 128;

const UNSEEN: u8 = 3;

pub(super) fn fit(width: u32, height: u32, pixels: u32, side: u32) -> (u32, u32) {
    let (w, h) = (f64::from(width), f64::from(height));
    let scale = (f64::from(pixels) / (w * h))
        .sqrt()
        .min(f64::from(side) / w.max(h))
        .min(1.0);
    let sized = |round: fn(f64) -> f64| {
        let [width, height] = [w, h].map(|length| (round(length * scale) as u32).max(1));
        (width, height)
    };
    match sized(f64::round) {
        (width, height) if width.saturating_mul(height) <= pixels => (width, height),
        _ => sized(f64::floor),
    }
}

pub(super) fn flatten(&[r, g, b, alpha]: &[u8; 4]) -> [u8; 3] {
    let (alpha, rest) = (u32::from(alpha), u32::from(u8::MAX - alpha));
    [r, g, b].map(|value| ((u32::from(value) * alpha + GREY * rest + 127) / 255) as u8)
}

impl Raster<'_> {
    pub(super) fn is_whole(&self) -> bool {
        let bytes = u64::from(self.width) * u64::from(self.height) * self.channels() as u64;
        bytes > 0 && bytes == self.data.len() as u64
    }

    pub(super) fn channels(&self) -> usize {
        if self.alpha { 4 } else { 3 }
    }

    pub(super) fn within(self, pixels: u32, side: u32, kernel: Kernel) -> Self {
        let (width, height) = fit(self.width, self.height, pixels, side);
        if (width, height) == (self.width, self.height) {
            self
        } else {
            resize(&self, width, height, kernel)
        }
    }

    pub(super) fn clear_share(&self) -> f64 {
        let (pixels, _) = self.data.as_chunks::<4>();
        let clear = pixels.iter().filter(|pixel| pixel[3] != u8::MAX).count();
        clear as f64 / pixels.len() as f64
    }

    pub(super) fn flattened(&self) -> Raster<'static> {
        let (pixels, _) = self.data.as_chunks::<4>();
        Raster {
            width: self.width,
            height: self.height,
            alpha: false,
            data: pixels.iter().flat_map(flatten).collect(),
        }
    }

    pub(super) fn tidy(self) -> Raster<'static> {
        let mut data = self.data.into_owned();
        let mut alpha = self.alpha;
        if alpha {
            let (pixels, _) = data.as_chunks_mut::<4>();
            alpha = pixels.iter().any(|pixel| pixel[3] != u8::MAX);
            if alpha {
                for pixel in pixels.iter_mut().filter(|pixel| pixel[3] <= UNSEEN) {
                    *pixel = [0; 4];
                }
            } else {
                let count = pixels.len();
                for index in 0..count {
                    data.copy_within(index * 4..index * 4 + 3, index * 3);
                }
                data.truncate(count * 3);
            }
        }
        Raster {
            width: self.width,
            height: self.height,
            alpha,
            data: Cow::Owned(data),
        }
    }

    pub(super) fn turned(self, turn: Orientation) -> Result<Raster<'static>, PictureError> {
        let (width, height, data) = (self.width, self.height, self.data.into_owned());
        let image = if self.alpha {
            ImageBuffer::from_raw(width, height, data).map(DynamicImage::ImageRgba8)
        } else {
            ImageBuffer::from_raw(width, height, data).map(DynamicImage::ImageRgb8)
        };
        let mut image = image.ok_or(PictureError::Corrupt)?;
        image.apply_orientation(turn);
        Ok(image.into())
    }

    pub(super) fn into_pixels(self) -> Pixels {
        Pixels {
            width: self.width,
            height: self.height,
            rgba: if self.alpha {
                self.data.into_owned()
            } else {
                let (pixels, _) = self.data.as_chunks::<3>();
                pixels
                    .iter()
                    .flat_map(|&[r, g, b]| [r, g, b, u8::MAX])
                    .collect()
            },
        }
    }
}

impl From<DynamicImage> for Raster<'static> {
    fn from(image: DynamicImage) -> Self {
        let (width, height) = (image.width(), image.height());
        let alpha = image.color().has_alpha();
        let data = if alpha {
            image.into_rgba8().into_raw()
        } else {
            image.into_rgb8().into_raw()
        };
        Raster {
            width,
            height,
            alpha,
            data: Cow::Owned(data),
        }
    }
}
