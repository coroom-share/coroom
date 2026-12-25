use std::io::Cursor;

use image::codecs::jpeg::JpegDecoder;
use image::codecs::png::PngDecoder;
use image::{DynamicImage, ImageDecoder, ImageResult, Limits};

use super::limits::{MAX_SIDE, STILL_MAX_BYTES, STILL_MAX_PIXELS};
use super::raster::Raster;
use super::scale::SOFT;
use super::source::refused;
use super::{Format, PictureError, Pixels};

const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR";

const JPEG_START: &[u8] = b"\xff\xd8\xff";

const DECODER_MAX_ALLOC: u64 = 4 * 1024 * 1024;

pub fn probe(bytes: &[u8]) -> Result<(Format, u16, u16), PictureError> {
    let (format, width, height) = if bytes.starts_with(PNG_START) {
        png(&bytes[PNG_START.len()..])?
    } else if bytes.starts_with(JPEG_START) {
        jpeg(&bytes[2..])?
    } else {
        return Err(PictureError::Unsupported);
    };
    if width == 0 || height == 0 {
        return Err(PictureError::Corrupt);
    }
    let pixels = u64::from(width) * u64::from(height);
    if bytes.len() > STILL_MAX_BYTES
        || width.max(height) > MAX_SIDE
        || pixels > u64::from(STILL_MAX_PIXELS)
    {
        return Err(PictureError::TooLarge);
    }
    Ok((format, width as u16, height as u16))
}

fn png(header: &[u8]) -> Result<(Format, u32, u32), PictureError> {
    let Some((size, [8, 2 | 6, 0, 0, 0])) = header
        .split_first_chunk::<8>()
        .and_then(|(size, rest)| Some((size, rest.first_chunk::<5>()?)))
    else {
        return Err(PictureError::Unsupported);
    };
    let [w0, w1, w2, w3, h0, h1, h2, h3] = *size;
    Ok((
        Format::Png,
        u32::from_be_bytes([w0, w1, w2, w3]),
        u32::from_be_bytes([h0, h1, h2, h3]),
    ))
}

fn jpeg(mut segments: &[u8]) -> Result<(Format, u32, u32), PictureError> {
    loop {
        let [0xff, marker, high, low, body @ ..] = segments else {
            return Err(PictureError::Corrupt);
        };
        let length = usize::from(u16::from_be_bytes([*high, *low]));
        match (marker, body) {
            (0xc0, [8, h1, h0, w1, w0, 3, ..]) => {
                let side = |high, low| u32::from(u16::from_be_bytes([high, low]));
                return Ok((Format::Jpeg, side(*w1, *w0), side(*h1, *h0)));
            }
            (0xc4 | 0xdb | 0xdd | 0xe0..=0xef | 0xfe, _) if length >= 2 => {
                segments = segments.get(2 + length..).unwrap_or_default();
            }
            _ => return Err(PictureError::Unsupported),
        }
    }
}

pub fn decode(bytes: &[u8], max_side: Option<u32>) -> Result<Pixels, PictureError> {
    let (format, width, height) = probe(bytes)?;
    let size = (u32::from(width), u32::from(height));
    let input = Cursor::new(bytes);
    let mut limits = Limits::no_limits();
    limits.max_alloc = Some(DECODER_MAX_ALLOC);
    let raster = match format {
        Format::Jpeg => still(JpegDecoder::new(input), size)?,
        Format::Png => still(PngDecoder::with_limits(input, limits), size)?,
    };
    let side = max_side.unwrap_or(MAX_SIDE).max(1);
    Ok(raster.within(u32::MAX, side, SOFT).into_pixels())
}

fn still(
    decoder: ImageResult<impl ImageDecoder>,
    size: (u32, u32),
) -> Result<Raster<'static>, PictureError> {
    let decoder = decoder.map_err(refused)?;
    if decoder.dimensions() != size || decoder.color_type().bytes_per_pixel() > 4 {
        return Err(PictureError::Corrupt);
    }
    Ok(DynamicImage::from_decoder(decoder).map_err(refused)?.into())
}
