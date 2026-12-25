use std::io::Cursor;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits};

use super::PictureError;
use super::colour::to_srgb;
use super::limits::{
    MAX_SIDE, SOURCE_MAX_ALLOC, SOURCE_MAX_PIXELS, SOURCE_MAX_SIDE, STILL_MAX_PIXELS,
};
use super::raster::Raster;
use super::scale::SHARP;

pub(super) fn read(source: &[u8]) -> Result<Raster<'static>, PictureError> {
    let format = image::guess_format(source).map_err(|_| PictureError::Unsupported)?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(PictureError::Unsupported);
    }
    let mut reader = ImageReader::with_format(Cursor::new(source), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(SOURCE_MAX_SIDE);
    limits.max_image_height = Some(SOURCE_MAX_SIDE);
    limits.max_alloc = Some(SOURCE_MAX_ALLOC);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(refused)?;
    let (width, height) = decoder.dimensions();
    let colour = decoder.color_type();
    let deep = colour.bytes_per_pixel() > colour.channel_count();
    let copies = 1 + u64::from(deep || is_progressive(source));
    let needed = decoder.total_bytes().saturating_mul(copies);
    if !is_allowed(width, height) || needed > SOURCE_MAX_ALLOC {
        return Err(PictureError::TooLarge);
    }
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let profile = decoder.icc_profile().ok().flatten();
    let image = DynamicImage::from_decoder(decoder).map_err(refused)?;
    let raster = shape(image.into())?;
    profile
        .and_then(|profile| to_srgb(&raster, &profile, colour.has_color()))
        .unwrap_or(raster)
        .turned(turn)
}

pub(super) fn is_allowed(width: u32, height: u32) -> bool {
    let pixels = u64::from(width) * u64::from(height);
    width.max(height) <= SOURCE_MAX_SIDE && pixels <= SOURCE_MAX_PIXELS
}

fn is_progressive(jpeg: &[u8]) -> bool {
    let mut rest = jpeg.get(2..).unwrap_or_default();
    while let [0xff, marker, high, low, ..] = rest {
        match marker {
            0xc2 | 0xc6 | 0xca | 0xce => return jpeg.starts_with(b"\xff\xd8"),
            0xda => return false,
            0xff => rest = &rest[1..],
            _ => {
                let length = usize::from(u16::from_be_bytes([*high, *low]));
                rest = rest.get(2 + length..).unwrap_or_default();
            }
        }
    }
    false
}

pub(super) fn shape(raster: Raster<'_>) -> Result<Raster<'static>, PictureError> {
    if !is_allowed(raster.width, raster.height) {
        return Err(PictureError::TooLarge);
    }
    if !raster.is_whole() {
        return Err(PictureError::Corrupt);
    }
    Ok(raster.within(STILL_MAX_PIXELS, MAX_SIDE, SHARP).tidy())
}

pub(super) fn refused(error: ImageError) -> PictureError {
    match error {
        ImageError::Limits(_) => PictureError::TooLarge,
        ImageError::Unsupported(_) => PictureError::Unsupported,
        _ => PictureError::Corrupt,
    }
}
