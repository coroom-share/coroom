use std::io::Read;
use std::num::NonZeroU64;

use gif::{DecodeOptions, Decoder, DecodingError, Frame, MemoryLimit};

use super::PictureError;
use super::canvas::Canvas;
use super::limits::{GIF_FRAME_MAX_BYTES, GIF_MAX_FRAMES, SOURCE_MAX_BYTES};
use super::lzw::{Unpacked, unpack};

const STARTS: [&[u8]; 2] = [b"GIF87a", b"GIF89a"];

const PASSES: [(usize, usize); 4] = [(0, 8), (4, 8), (2, 4), (1, 2)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Source,
    Received,
}

pub(super) struct Outline {
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) frames: usize,
}

pub(super) fn is_gif(bytes: &[u8]) -> bool {
    STARTS.iter().any(|start| bytes.starts_with(start))
}

pub(super) fn open<R: Read>(input: R, origin: Origin) -> Result<Decoder<R>, PictureError> {
    let mut options = DecodeOptions::new();
    options.check_frame_consistency(origin == Origin::Received);
    options.skip_frame_decoding(true);
    let most = match origin {
        Origin::Source => SOURCE_MAX_BYTES,
        Origin::Received => GIF_FRAME_MAX_BYTES,
    };
    if let Some(bytes) = NonZeroU64::new(most as u64) {
        options.set_memory_limit(MemoryLimit::Bytes(bytes));
    }
    options.read_info(input).map_err(refused)
}

pub(super) fn refused(error: DecodingError) -> PictureError {
    match error {
        DecodingError::MemoryLimit | DecodingError::OutOfMemory => PictureError::TooLarge,
        _ => PictureError::Corrupt,
    }
}

pub(super) fn survey(bytes: &[u8], origin: Origin) -> Result<Outline, PictureError> {
    let mut decoder = open(bytes, origin)?;
    let (mut width, mut height) = (decoder.width(), decoder.height());
    let mut frames = 0;
    loop {
        let frame = match decoder.read_next_frame() {
            Ok(Some(frame)) => frame,
            Ok(None) => break,
            Err(_) if origin == Origin::Source && frames > 0 => break,
            Err(error) => return Err(refused(error)),
        };
        if frames == 0 {
            let reach =
                |start: u16, length| start.checked_add(length).ok_or(PictureError::TooLarge);
            width = width.max(reach(frame.left, frame.width)?);
            height = height.max(reach(frame.top, frame.height)?);
        }
        if origin == Origin::Received && (frame.width == 0 || frame.height == 0) {
            return Err(PictureError::Corrupt);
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

pub(super) fn draw(frame: &Frame<'_>, most: usize) -> Result<Unpacked, PictureError> {
    let (width, height) = (usize::from(frame.width), usize::from(frame.height));
    if width * height > most {
        return Err(PictureError::TooLarge);
    }
    let mut drawn = unpack(&frame.buffer, width * height).ok_or(PictureError::Corrupt)?;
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

pub(super) struct Frames<R: Read> {
    decoder: Decoder<R>,
    pub(super) canvas: Canvas,
}

impl<R: Read> Frames<R> {
    pub(super) fn open(
        input: R,
        origin: Origin,
        (width, height): (u16, u16),
    ) -> Result<Self, PictureError> {
        Ok(Self {
            decoder: open(input, origin)?,
            canvas: Canvas::new(width, height),
        })
    }

    pub(super) fn rewind(&mut self, input: R) -> Result<(), PictureError> {
        self.decoder = open(input, Origin::Received)?;
        self.canvas.clear();
        Ok(())
    }

    pub(super) fn next(&mut self) -> Result<Option<u16>, PictureError> {
        let Some(frame) = self.decoder.read_next_frame().map_err(refused)? else {
            return Ok(None);
        };
        let (drawn, delay) = (draw(frame, self.canvas.pixels())?, frame.delay);
        if let Some(frame) = self.decoder.current_frame_info() {
            let global = self.decoder.global_palette().unwrap_or_default();
            self.canvas.show(frame, &drawn.pixels, global);
        }
        Ok(Some(delay))
    }
}
