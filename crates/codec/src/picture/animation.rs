use std::borrow::Cow;

use gif::{Encoder, EncodingError, Frame};

use super::frames::{Frames, Origin, Outline, draw, open, refused, survey};
use super::limits::{
    GIF_FRAME_MAX_BYTES, GIF_MAX_BYTES, GIF_MAX_PIXELS, MAX_SIDE, SOURCE_MAX_BYTES,
};
use super::lzw::Unpacked;
use super::sink::{Sink, WhenFull};
use super::{Format, Picture, PictureError, encode, preview, received, source};

pub(super) fn prepare(bytes: &[u8]) -> Result<Picture, PictureError> {
    let outline = survey(bytes, Origin::Source)?;
    let size = (outline.width, outline.height);
    let (width, height) = (u32::from(size.0), u32::from(size.1));
    if outline.frames == 1 && source::is_allowed(width, height) {
        let mut frames = Frames::open(bytes, Origin::Source, size)?;
        frames.next()?.ok_or(PictureError::Corrupt)?;
        return encode::still(source::shape(frames.canvas.raster())?);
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
        width: size.0,
        height: size.1,
        preview: preview::of(&received::first_frame(&sink.bytes, size)?),
        bytes: sink.bytes,
    })
}

fn rebuild(bytes: &[u8], outline: &Outline, sink: &mut Sink) -> Result<(), PictureError> {
    let failed = |_: EncodingError| PictureError::Encode;
    let mut decoder = open(bytes, Origin::Source)?;
    let palette = decoder.global_palette().unwrap_or_default();
    let mut encoder = Encoder::new(sink, outline.width, outline.height, palette).map_err(failed)?;
    encoder.set_repeat(decoder.repeat()).map_err(failed)?;
    for _ in 0..outline.frames {
        let frame = decoder.read_next_frame().map_err(refused)?;
        let frame = frame.ok_or(PictureError::Corrupt)?;
        let drawn = draw(frame, SOURCE_MAX_BYTES)?;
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
    let palette = frame.palette.clone();
    if width == 0 || height == 0 {
        return encoder.write_frame(&Frame {
            delay: frame.delay,
            width: 1,
            height: 1,
            transparent: Some(0),
            palette,
            buffer: Cow::Borrowed(&[0]),
            ..Frame::default()
        });
    }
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
    if whole && codes.first() > Some(&1) && codes.len() <= GIF_FRAME_MAX_BYTES {
        return encoder.write_lzw_pre_encoded_frame(&shown(frame.interlaced, codes.into()));
    }
    let rows = drawn.pixels.chunks_exact(frame.width.into());
    let rows = rows
        .take(height.into())
        .flat_map(|row| &row[..width.into()]);
    encoder.write_frame(&shown(false, rows.copied().collect()))
}
