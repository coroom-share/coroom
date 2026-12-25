use std::io::Read;
use std::num::NonZeroU64;

use gif::{DecodeOptions, Decoder, DecodingError, MemoryLimit};

use super::PictureError;
use super::canvas::Canvas;
use super::limits::{GIF_MAX_FRAMES, SOURCE_MAX_BYTES};

const STARTS: [&[u8]; 2] = [b"GIF87a", b"GIF89a"];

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

pub(super) fn options(origin: Origin, frame: u64) -> DecodeOptions {
    let mut options = DecodeOptions::new();
    options.check_frame_consistency(origin == Origin::Received);
    if let Some(bytes) = NonZeroU64::new(frame.max(SOURCE_MAX_BYTES as u64)) {
        options.set_memory_limit(MemoryLimit::Bytes(bytes));
    }
    options
}

pub(super) fn refused(error: DecodingError) -> PictureError {
    match error {
        DecodingError::MemoryLimit | DecodingError::OutOfMemory => PictureError::TooLarge,
        _ => PictureError::Corrupt,
    }
}

pub(super) fn survey(bytes: &[u8], origin: Origin) -> Result<Outline, PictureError> {
    let mut options = options(origin, 0);
    options.skip_frame_decoding(true);
    let mut decoder = options.read_info(bytes).map_err(refused)?;
    let (mut width, mut height) = (decoder.width(), decoder.height());
    let mut frames = 0;
    loop {
        let frame = match decoder.next_frame_info() {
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
        if frame.width == 0 || frame.height == 0 {
            return Err(PictureError::Corrupt);
        }
        frames += 1;
        if frames > GIF_MAX_FRAMES {
            return Err(PictureError::TooLarge);
        }
    }
    if frames == 0 {
        return Err(PictureError::Corrupt);
    }
    Ok(Outline {
        width,
        height,
        frames,
    })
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
        let options = options(origin, u64::from(width) * u64::from(height));
        Ok(Self {
            decoder: options.read_info(input).map_err(refused)?,
            canvas: Canvas::new(width, height),
        })
    }

    pub(super) fn next(&mut self) -> Result<Option<u16>, PictureError> {
        self.decoder.read_next_frame().map_err(refused)?;
        Ok(self.decoder.current_frame_info().map(|frame| {
            let global = self.decoder.global_palette().unwrap_or_default();
            self.canvas.show(frame, global);
            frame.delay
        }))
    }
}
