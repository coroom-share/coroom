use std::borrow::Cow;

use gif::{Encoder, EncodingError, Frame};

use super::film::most_codes;
use super::frames::{Outline, draw, first, open, refused, survey};
use super::limits::{GIF_MAX_BYTES, GIF_MAX_PIXELS, MAX_SIDE};
use super::lzw::Unpacked;
use super::sink::{Sink, WhenFull};
use super::{Format, Picture, PictureError, encode, preview, received, source};

const STILL_BYTES_A_PIXEL: u64 = 6;

pub(super) fn prepare(bytes: &[u8], most_pixels: u32) -> Result<Picture, PictureError> {
    let outline = survey(bytes)?;
    let (width, height) = (outline.width.into(), outline.height.into());
    if outline.frames == 1 {
        if !source::is_allowed(width, height, STILL_BYTES_A_PIXEL, most_pixels) {
            return Err(PictureError::TooLarge);
        }
        return encode::still(source::shape(first(bytes, &outline)?.raster())?);
    }
    if width * height > GIF_MAX_PIXELS || width.max(height) > MAX_SIDE {
        return Err(PictureError::TooLarge);
    }
    let mut sink = Sink::new(GIF_MAX_BYTES, WhenFull::Stop);
    let written = rebuild(bytes, &outline, &mut sink);
    if sink.is_full() {
        return Err(PictureError::TooLarge);
    }
    written?;
    Ok(Picture {
        format: Format::Gif,
        width: outline.width,
        height: outline.height,
        preview: preview::of(&received::first_frame(&sink.bytes)?),
        bytes: sink.bytes,
    })
}

fn rebuild(bytes: &[u8], outline: &Outline, sink: &mut Sink) -> Result<(), PictureError> {
    let failed = |_: EncodingError| PictureError::Encode;
    let mut decoder = open(bytes)?;
    let palette = decoder.global_palette().unwrap_or_default();
    let mut encoder = Encoder::new(sink, outline.width, outline.height, palette).map_err(failed)?;
    encoder.set_repeat(decoder.repeat()).map_err(failed)?;
    for _ in 0..outline.frames {
        let frame = decoder.read_next_frame().map_err(refused)?;
        let frame = frame.ok_or(PictureError::Corrupt)?;
        let codes = frame.buffer.iter().copied();
        let drawn = draw(frame, codes, GIF_MAX_PIXELS as usize)?;
        write(&mut encoder, frame, &drawn, outline).map_err(failed)?;
    }
    encoder.into_inner().map(|_| ()).map_err(failed)
}

fn write(
    encoder: &mut Encoder<&mut Sink>,
    frame: &Frame<'_>,
    drawn: &Unpacked,
    outline: &Outline,
) -> Result<(), EncodingError> {
    let width = outline.width.saturating_sub(frame.left).min(frame.width);
    let height = outline.height.saturating_sub(frame.top).min(frame.height);
    if width == 0 || height == 0 {
        return encoder.write_frame(&Frame {
            delay: frame.delay,
            width: 1,
            height: 1,
            transparent: Some(0),
            palette: Some(vec![0; 6]),
            buffer: Cow::Borrowed(&[0]),
            ..Frame::default()
        });
    }
    let palette = frame.palette.clone();
    let shown = |interlaced, buffer| Frame {
        needs_user_input: false,
        interlaced,
        width,
        height,
        palette,
        buffer,
        ..*frame
    };
    let whole = (width, height) == (frame.width, frame.height);
    let codes = drawn.cut(&frame.buffer);
    if whole && codes.first() > Some(&1) && codes.len() <= most_codes(width, height) {
        return encoder.write_lzw_pre_encoded_frame(&shown(frame.interlaced, codes.into()));
    }
    let rows = drawn.pixels.chunks_exact(frame.width.into());
    let rows = rows
        .take(height.into())
        .flat_map(|row| &row[..width.into()]);
    encoder.write_frame(&shown(false, rows.copied().collect()))
}
