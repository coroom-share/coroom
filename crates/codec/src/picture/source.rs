use std::io::Cursor;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits};

use super::PictureError;
use super::colour::to_srgb;
use super::limits::{
    MAX_SIDE, SOURCE_MAX_ALLOC, SOURCE_MAX_EXTRAS, SOURCE_MAX_PIXELS, SOURCE_MAX_SIDE,
    STILL_MAX_PIXELS,
};
use super::raster::Raster;
use super::scale::SHARP;
use super::weight::{bytes_a_pixel, claims_too_much};

pub(super) fn read(source: &[u8], most_pixels: u32) -> Result<Raster<'static>, PictureError> {
    let format = image::guess_format(source).map_err(|_| PictureError::Unsupported)?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(PictureError::Unsupported);
    }
    if format == ImageFormat::WebP && claims_too_much(source) {
        return Err(PictureError::Corrupt);
    }
    let mut reader = ImageReader::with_format(Cursor::new(source), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(SOURCE_MAX_SIDE);
    limits.max_image_height = Some(SOURCE_MAX_SIDE);
    limits.max_alloc = Some(SOURCE_MAX_EXTRAS);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(refused)?;
    let (width, height) = decoder.dimensions();
    let colour = decoder.color_type();
    let weight = bytes_a_pixel(source, format, colour);
    if !is_allowed(width, height, weight, most_pixels) {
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

pub(super) fn is_allowed(width: u32, height: u32, bytes_a_pixel: u64, most_pixels: u32) -> bool {
    let pixels = u64::from(width) * u64::from(height);
    width.max(height) <= SOURCE_MAX_SIDE
        && pixels <= most_pixels.min(SOURCE_MAX_PIXELS).into()
        && pixels * bytes_a_pixel <= SOURCE_MAX_ALLOC
}

pub(super) fn shape(raster: Raster<'_>) -> Result<Raster<'static>, PictureError> {
    let weight = raster.channels() as u64;
    if !is_allowed(raster.width, raster.height, weight, SOURCE_MAX_PIXELS) {
        return Err(PictureError::TooLarge);
    }
    if !raster.is_whole() {
        return Err(PictureError::Corrupt);
    }
    Ok(raster.within(STILL_MAX_PIXELS, MAX_SIDE, SHARP).tidy())
}

fn refused(error: ImageError) -> PictureError {
    match error {
        ImageError::Limits(_) => PictureError::TooLarge,
        ImageError::Unsupported(_) => PictureError::Unsupported,
        _ => PictureError::Corrupt,
    }
}
