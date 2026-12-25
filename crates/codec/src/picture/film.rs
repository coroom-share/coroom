use std::borrow::Cow;

use gif::{DisposalMethod, Frame};

use super::PictureError;
use super::canvas::Canvas;
use super::frames::draw;
use super::limits::GIF_MAX_FRAMES;

const HEAD: usize = 13;

const LOOP: &[u8] = b"\x21\xff\x0bNETSCAPE2.0\x03\x01";

pub(super) struct Film {
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) first: usize,
    colours: usize,
}

type Step<'a> = (Frame<'a>, usize);

impl Film {
    pub(super) fn open(bytes: &[u8]) -> Result<Self, PictureError> {
        let Some((head, rest)) = bytes.split_first_chunk::<HEAD>() else {
            return Err(PictureError::Corrupt);
        };
        let [
            b'G',
            b'I',
            b'F',
            b'8',
            b'9',
            b'a',
            w0,
            w1,
            h0,
            h1,
            shape,
            0,
            0,
        ] = *head
        else {
            return Err(PictureError::Unsupported);
        };
        if shape & 0x88 != 0x80 {
            return Err(PictureError::Unsupported);
        }
        let colours = palette(shape);
        let mut first = HEAD + colours;
        if let Some([_, _, 0, ..]) = rest.get(colours..).and_then(|rest| rest.strip_prefix(LOOP)) {
            first += LOOP.len() + 3;
        }
        Ok(Self {
            width: u16::from_le_bytes([w0, w1]),
            height: u16::from_le_bytes([h0, h1]),
            first,
            colours,
        })
    }

    pub(super) fn check(&self, bytes: &[u8]) -> Result<(), PictureError> {
        let (mut at, mut frames) = (self.first, 0);
        while let Some((_, next)) = self.step(bytes, at)? {
            (at, frames) = (next, frames + 1);
            if frames > GIF_MAX_FRAMES {
                return Err(PictureError::TooLarge);
            }
        }
        if frames < 2 {
            return Err(PictureError::Unsupported);
        }
        Ok(())
    }

    pub(super) fn show(
        &self,
        bytes: &[u8],
        at: usize,
        canvas: &mut Canvas,
    ) -> Result<Option<(u16, usize)>, PictureError> {
        let Some((frame, next)) = self.step(bytes, at)? else {
            return Ok(None);
        };
        let (size, blocks) = frame.buffer.split_at(1);
        let codes = blocks.chunks(256).flat_map(|block| &block[1..]);
        let drawn = draw(&frame, size.iter().chain(codes).copied(), canvas.pixels())?;
        canvas.show(&frame, &drawn.pixels, &bytes[HEAD..][..self.colours]);
        Ok(Some((frame.delay, next)))
    }

    fn step<'a>(&self, bytes: &'a [u8], at: usize) -> Result<Option<Step<'a>>, PictureError> {
        let rest = bytes.get(at..).unwrap_or_default();
        if rest == [0x3b] {
            return Ok(None);
        }
        let Some((head, rest)) = rest.split_first_chunk::<18>() else {
            return Err(PictureError::Corrupt);
        };
        let [0x21, 0xf9, 4, control, d0, d1, clear, 0, 0x2c, place @ ..] = *head else {
            return Err(PictureError::Unsupported);
        };
        let [l0, l1, t0, t1, w0, w1, h0, h1, shape] = place;
        if control & !0x0d != 0 || !matches!(shape & !0x40, 0 | 0x80..=0x87) {
            return Err(PictureError::Unsupported);
        }
        let colours = palette(shape);
        let (local, data) = rest
            .split_at_checked(colours)
            .ok_or(PictureError::Corrupt)?;
        let codes = codes(data).ok_or(PictureError::Corrupt)?;
        let frame = Frame {
            left: u16::from_le_bytes([l0, l1]),
            top: u16::from_le_bytes([t0, t1]),
            width: u16::from_le_bytes([w0, w1]),
            height: u16::from_le_bytes([h0, h1]),
            delay: u16::from_le_bytes([d0, d1]),
            dispose: DisposalMethod::from_u8(control >> 2).unwrap_or(DisposalMethod::Any),
            transparent: (control & 1 != 0).then_some(clear),
            needs_user_input: false,
            interlaced: shape & 0x40 != 0,
            palette: (colours > 0).then(|| local.to_vec()),
            buffer: Cow::Borrowed(codes),
        };
        self.holds(&frame).ok_or(PictureError::Corrupt)?;
        let lengths = (codes.len() - 1).div_ceil(256);
        if codes.len() - lengths > most_codes(frame.width, frame.height) {
            return Err(PictureError::Unsupported);
        }
        Ok(Some((frame, at + head.len() + colours + codes.len() + 1)))
    }

    fn holds(&self, frame: &Frame<'_>) -> Option<()> {
        let right = frame.left.checked_add(frame.width)?;
        let bottom = frame.top.checked_add(frame.height)?;
        let filled = frame.width > 0 && frame.height > 0;
        (filled && right <= self.width && bottom <= self.height).then_some(())
    }
}

pub(super) fn most_codes(width: u16, height: u16) -> usize {
    2 * usize::from(width) * usize::from(height) + 16
}

fn palette(shape: u8) -> usize {
    if shape & 0x80 == 0 {
        0
    } else {
        6 << (shape & 7)
    }
}

fn codes(data: &[u8]) -> Option<&[u8]> {
    if !matches!(data.first(), Some(2..=8)) {
        return None;
    }
    let mut at = 1;
    while data.get(at) == Some(&255) {
        at += 256;
    }
    let last = usize::from(*data.get(at)?);
    let end = if last == 0 { at } else { at + 1 + last };
    (data.get(end) == Some(&0)).then(|| &data[..end])
}
