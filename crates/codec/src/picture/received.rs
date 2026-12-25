use std::io::Cursor;

use image::codecs::jpeg::JpegDecoder;
use image::codecs::png::PngDecoder;
use image::{DynamicImage, ImageDecoder, ImageResult, Limits};

use super::canvas::Canvas;
use super::film::Film;
use super::limits::MAX_SIDE;
use super::probe::probe;
use super::raster::Raster;
use super::scale::SOFT;
use super::{Format, PictureError, Pixels};

const DECODER_MAX_ALLOC: u64 = 4 * 1024 * 1024;

pub fn decode(bytes: &[u8], max_side: Option<u32>) -> Result<Pixels, PictureError> {
    let (format, width, height) = probe(bytes)?;
    let size = (width.into(), height.into());
    let input = Cursor::new(bytes);
    let mut limits = Limits::no_limits();
    limits.max_alloc = Some(DECODER_MAX_ALLOC);
    let raster = match format {
        Format::Jpeg => still(JpegDecoder::new(input), size),
        Format::Png => still(PngDecoder::with_limits(input, limits), size),
        Format::Gif => Some(first_frame(bytes)?),
    };
    let raster = raster.ok_or(PictureError::Corrupt)?;
    let side = max_side.unwrap_or(MAX_SIDE).max(1);
    Ok(raster.within(u32::MAX, side, SOFT).into_pixels())
}

fn still(decoder: ImageResult<impl ImageDecoder>, size: (u32, u32)) -> Option<Raster<'static>> {
    let decoder = decoder.ok()?;
    if decoder.dimensions() != size || decoder.color_type().bytes_per_pixel() > 4 {
        return None;
    }
    Some(DynamicImage::from_decoder(decoder).ok()?.into())
}

pub(super) fn first_frame(bytes: &[u8]) -> Result<Raster<'static>, PictureError> {
    let film = Film::open(bytes)?;
    let mut canvas = Canvas::new(film.width, film.height);
    let shown = film.show(bytes, film.first, &mut canvas)?;
    shown.ok_or(PictureError::Corrupt)?;
    Ok(canvas.raster().tidy())
}
