use std::num::NonZeroU64;

use gif::{DecodeOptions, Decoder, DecodingError, Frame, MemoryLimit};

use super::PictureError;
use super::canvas::Canvas;
use super::limits::{GIF_MAX_FRAMES, SOURCE_MAX_BYTES};
use super::lzw::{Unpacked, unpack};

const STARTS: [&[u8]; 2] = [b"GIF87a", b"GIF89a"];

const PASSES: [(usize, usize); 4] = [(0, 8), (4, 8), (2, 4), (1, 2)];

pub(super) struct Outline {
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) frames: usize,
}

pub(super) fn is_gif(bytes: &[u8]) -> bool {
    STARTS.iter().any(|start| bytes.starts_with(start))
}

pub(super) fn open(source: &[u8]) -> Result<Decoder<&[u8]>, PictureError> {
    let mut options = DecodeOptions::new();
    options.skip_frame_decoding(true);
    if let Some(bytes) = NonZeroU64::new(SOURCE_MAX_BYTES as u64) {
        options.set_memory_limit(MemoryLimit::Bytes(bytes));
    }
    options.read_info(source).map_err(refused)
}

pub(super) fn refused(error: DecodingError) -> PictureError {
    match error {
        DecodingError::MemoryLimit | DecodingError::OutOfMemory => PictureError::TooLarge,
        _ => PictureError::Corrupt,
    }
}

pub(super) fn moves(source: &[u8]) -> bool {
    open(source)
        .is_ok_and(|mut decoder| (0..2).all(|_| matches!(decoder.read_next_frame(), Ok(Some(_)))))
}

pub(super) fn survey(source: &[u8]) -> Result<Outline, PictureError> {
    let mut decoder = open(source)?;
    let (mut width, mut height) = (decoder.width(), decoder.height());
    let mut frames = 0;
    loop {
        let frame = match decoder.read_next_frame() {
            Ok(Some(frame)) => frame,
            Ok(None) => break,
            Err(_) if frames > 0 => break,
            Err(error) => return Err(refused(error)),
        };
        if frames == 0 {
            let reach =
                |start: u16, length| start.checked_add(length).ok_or(PictureError::TooLarge);
            width = width.max(reach(frame.left, frame.width)?);
            height = height.max(reach(frame.top, frame.height)?);
        }
        frames += 1;
        if frames > GIF_MAX_FRAMES {
            return Err(PictureError::TooLarge);
        }
    }
    if frames == 0 || width == 0 || height == 0 {
        return Err(PictureError::Corrupt);
    }
    Ok(Outline {
        width,
        height,
        frames,
    })
}

pub(super) fn first(source: &[u8], outline: &Outline) -> Result<Canvas, PictureError> {
    let mut decoder = open(source)?;
    let palette = decoder.global_palette().unwrap_or_default().to_vec();
    let frame = decoder.read_next_frame().map_err(refused)?;
    let frame = frame.ok_or(PictureError::Corrupt)?;
    let mut canvas = Canvas::new(outline.width, outline.height);
    let drawn = draw(frame, frame.buffer.iter().copied(), canvas.pixels())?;
    canvas.show(frame, &drawn.pixels, &palette);
    Ok(canvas)
}

pub(super) fn draw(
    frame: &Frame<'_>,
    codes: impl Iterator<Item = u8>,
    most: usize,
) -> Result<Unpacked, PictureError> {
    let (width, height) = (usize::from(frame.width), usize::from(frame.height));
    if width * height > most {
        return Err(PictureError::TooLarge);
    }
    let mut drawn = unpack(codes, width * height).ok_or(PictureError::Corrupt)?;
    if frame.interlaced {
        let rows = PASSES
            .into_iter()
            .flat_map(|(first, step)| (first..height).step_by(step));
        let mut straight = vec![0; drawn.pixels.len()];
        for (row, line) in rows.zip(drawn.pixels.chunks_exact(width.max(1))) {
            straight[row * width..][..width].copy_from_slice(line);
        }
        drawn.pixels = straight;
    }
    Ok(drawn)
}
