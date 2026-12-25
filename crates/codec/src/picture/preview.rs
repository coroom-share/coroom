use std::borrow::Cow;

use super::limits::PREVIEW_MAX_SIDE;
use super::raster::{Raster, fit};
use super::scale::{BLURRED, SOFT, resize};
use super::{Pixels, Preview};

const GREY: u8 = 128;

const PLACEHOLDER_MAX_SIDE: u32 = 1024;

pub(super) fn of(raster: &Raster<'_>) -> Preview {
    let (width, height) = fit(raster.width, raster.height, u32::MAX, PREVIEW_MAX_SIDE);
    let small = resize(raster, width, height, SOFT);
    let rgb = if small.alpha {
        let (pixels, _) = small.data.as_chunks::<4>();
        pixels.iter().flat_map(flatten).collect()
    } else {
        small.data.into_owned()
    };
    Preview {
        width: width as u8,
        height: height as u8,
        rgb,
    }
}

fn flatten(&[r, g, b, alpha]: &[u8; 4]) -> [u8; 3] {
    let (alpha, rest) = (u32::from(alpha), u32::from(u8::MAX - alpha));
    [r, g, b].map(|value| ((u32::from(value) * alpha + u32::from(GREY) * rest + 127) / 255) as u8)
}

pub fn preview_rgba(preview: &Preview, side: u32) -> Pixels {
    let raster = Raster {
        width: preview.width.into(),
        height: preview.height.into(),
        alpha: false,
        data: Cow::Borrowed(&preview.rgb),
    };
    if !raster.is_whole() {
        return Pixels {
            width: 1,
            height: 1,
            rgba: vec![GREY, GREY, GREY, u8::MAX],
        };
    }
    let side = side.clamp(1, PLACEHOLDER_MAX_SIDE);
    let longest = raster.width.max(raster.height);
    let [width, height] =
        [raster.width, raster.height].map(|length| (length * side / longest).max(1));
    resize(&raster, width, height, BLURRED).into_pixels()
}
