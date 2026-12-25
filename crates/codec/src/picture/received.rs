use std::io::Cursor;

use image::codecs::jpeg::JpegDecoder;
use image::codecs::png::PngDecoder;
use image::{DynamicImage, ImageDecoder, ImageResult, Limits};

use super::frames::{Frames, Origin};
use super::limits::MAX_SIDE;
use super::probe::probe;
use super::raster::Raster;
use super::scale::SOFT;
use super::source::refused;
use super::{Format, PictureError, Pixels};

const DECODER_MAX_ALLOC: u64 = 4 * 1024 * 1024;

pub fn decode(bytes: &[u8], max_side: Option<u32>) -> Result<Pixels, PictureError> {
    let (format, width, height) = probe(bytes)?;
    let size = (width, height);
    let input = Cursor::new(bytes);
    let mut limits = Limits::no_limits();
    limits.max_alloc = Some(DECODER_MAX_ALLOC);
    let raster = match format {
        Format::Jpeg => still(JpegDecoder::new(input), size)?,
        Format::Png => still(PngDecoder::with_limits(input, limits), size)?,
        Format::Gif => first_frame(bytes, size)?,
    };
    let side = max_side.unwrap_or(MAX_SIDE).max(1);
    Ok(raster.within(u32::MAX, side, SOFT).into_pixels())
}

fn still(
    decoder: ImageResult<impl ImageDecoder>,
    (width, height): (u16, u16),
) -> Result<Raster<'static>, PictureError> {
    let decoder = decoder.map_err(refused)?;
    let size = (width.into(), height.into());
    if decoder.dimensions() != size || decoder.color_type().bytes_per_pixel() > 4 {
        return Err(PictureError::Corrupt);
    }
    Ok(DynamicImage::from_decoder(decoder).map_err(refused)?.into())
}

pub(super) fn first_frame(bytes: &[u8], size: (u16, u16)) -> Result<Raster<'static>, PictureError> {
    let mut frames = Frames::open(bytes, Origin::Received, size)?;
    frames.next()?.ok_or(PictureError::Corrupt)?;
    Ok(frames.canvas.raster().tidy())
}
