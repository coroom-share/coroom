use std::borrow::Cow;

use gif::{Encoder, EncodingError, Frame};

use super::frames::{Frames, Origin, Outline, options, refused, survey};
use super::limits::{GIF_MAX_BYTES, GIF_MAX_PIXELS, MAX_SIDE, SOURCE_MAX_SIDE};
use super::sink::Sink;
use super::{Format, Picture, PictureError, encode, preview, received, source};

pub(super) fn prepare(bytes: &[u8]) -> Result<Picture, PictureError> {
    let outline = survey(bytes, Origin::Source)?;
    let size = (outline.width, outline.height);
    let longest = u32::from(size.0.max(size.1));
    let pixels = u32::from(size.0) * u32::from(size.1);
    if outline.frames == 1 && longest <= SOURCE_MAX_SIDE {
        let mut frames = Frames::open(bytes, Origin::Source, size)?;
        frames.next()?.ok_or(PictureError::Corrupt)?;
        return encode::still(source::shape(frames.canvas.raster())?);
    }
    if pixels > GIF_MAX_PIXELS || longest > MAX_SIDE {
        return Err(PictureError::TooLarge);
    }
    let mut sink = Sink::new(GIF_MAX_BYTES);
    let written = rebuild(bytes, &outline, &mut sink);
    if sink.full {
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
    let decoder = options(Origin::Source, 0).read_info(bytes);
    let mut decoder = decoder.map_err(refused)?;
    let palette = decoder.global_palette().unwrap_or_default();
    let mut encoder = Encoder::new(sink, outline.width, outline.height, palette).map_err(failed)?;
    encoder.set_repeat(decoder.repeat()).map_err(failed)?;
    for _ in 0..outline.frames {
        let frame = decoder.read_next_frame().map_err(refused)?;
        let frame = frame.ok_or(PictureError::Corrupt)?;
        encoder
            .write_frame(&inside(frame, outline))
            .map_err(failed)?;
    }
    encoder.into_inner().map(|_| ()).map_err(failed)
}

fn inside<'a>(frame: &'a Frame<'_>, outline: &Outline) -> Frame<'a> {
    let width = outline.width.saturating_sub(frame.left).min(frame.width);
    let height = outline.height.saturating_sub(frame.top).min(frame.height);
    let palette = frame.palette.clone();
    if width == 0 || height == 0 {
        return Frame {
            delay: frame.delay,
            width: 1,
            height: 1,
            transparent: Some(0),
            palette,
            buffer: Cow::Borrowed(&[0]),
            ..Frame::default()
        };
    }
    let buffer = if (width, height) == (frame.width, frame.height) {
        Cow::Borrowed(&*frame.buffer)
    } else {
        let rows = frame.buffer.chunks_exact(frame.width.into());
        rows.take(height.into())
            .flat_map(|row| &row[..width.into()])
            .copied()
            .collect()
    };
    Frame {
        needs_user_input: false,
        interlaced: false,
        width,
        height,
        palette,
        buffer,
        ..*frame
    }
}
