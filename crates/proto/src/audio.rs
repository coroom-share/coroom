use std::fmt;

use crate::media::{ObjectHeader, Track};

pub const AUDIO_HEADER_LEN: usize = 10;

pub const MAX_FRAMES: u8 = 2;

pub const MAX_REDUNDANT: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioHeaderError {
    Truncated(usize),
    BadFrames(u8),
    UnknownFlags(u8),
    BadRedundancy,
}

impl fmt::Display for AudioHeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AudioHeaderError::Truncated(len) => write!(
                f,
                "truncated audio header: {len} of {AUDIO_HEADER_LEN} bytes"
            ),
            AudioHeaderError::BadFrames(frames) => {
                write!(f, "invalid audio frame count: {frames}")
            }
            AudioHeaderError::UnknownFlags(flags) => {
                write!(f, "undefined audio flags: {flags:#010b}")
            }
            AudioHeaderError::BadRedundancy => f.write_str("invalid audio redundancy block"),
        }
    }
}

impl std::error::Error for AudioHeaderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioHeader {
    pub seq: u32,
    pub capture_us: u32,
    pub frames: u8,
    pub flags: u8,
}

impl AudioHeader {
    pub const DTX: u8 = 0b0000_0001;
    pub const FEC: u8 = 0b0000_0010;
    pub const DRED: u8 = 0b0000_0100;
    pub const REDUNDANT: u8 = 0b0000_1000;
    pub const KNOWN_FLAGS: u8 = Self::DTX | Self::FEC | Self::DRED | Self::REDUNDANT;

    pub fn write_to(&self, out: &mut [u8; AUDIO_HEADER_LEN]) {
        out[0..4].copy_from_slice(&self.seq.to_be_bytes());
        out[4..8].copy_from_slice(&self.capture_us.to_be_bytes());
        out[8] = self.frames;
        out[9] = self.flags;
    }

    pub fn to_bytes(&self) -> [u8; AUDIO_HEADER_LEN] {
        let mut out = [0; AUDIO_HEADER_LEN];
        self.write_to(&mut out);
        out
    }

    pub fn parse(bytes: &[u8]) -> Result<(AudioHeader, &[u8]), AudioHeaderError> {
        let Some((raw, rest)) = bytes.split_first_chunk::<AUDIO_HEADER_LEN>() else {
            return Err(AudioHeaderError::Truncated(bytes.len()));
        };
        let header = AudioHeader {
            seq: u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]),
            capture_us: u32::from_be_bytes([raw[4], raw[5], raw[6], raw[7]]),
            frames: raw[8],
            flags: raw[9],
        };
        if header.frames == 0 || header.frames > MAX_FRAMES {
            return Err(AudioHeaderError::BadFrames(header.frames));
        }
        if header.flags & !Self::KNOWN_FLAGS != 0 {
            return Err(AudioHeaderError::UnknownFlags(header.flags));
        }
        Ok((header, rest))
    }

    pub const fn is_dtx(&self) -> bool {
        self.flags & Self::DTX != 0
    }
}

pub type Redundant<'a> = ([&'a [u8]; MAX_REDUNDANT], usize);

pub fn split_redundant(flags: u8, body: &[u8]) -> Result<(Redundant<'_>, &[u8]), AudioHeaderError> {
    let mut blocks: [&[u8]; MAX_REDUNDANT] = [&[]; MAX_REDUNDANT];
    if flags & AudioHeader::REDUNDANT == 0 {
        return Ok(((blocks, 0), body));
    }
    let bad = AudioHeaderError::BadRedundancy;
    let (&count, mut rest) = body.split_first().ok_or(bad.clone())?;
    let count = usize::from(count);
    if count == 0 || count > MAX_REDUNDANT {
        return Err(bad);
    }
    let mut lens = [0usize; MAX_REDUNDANT];
    for len in lens.iter_mut().take(count) {
        let (raw, tail) = rest.split_first_chunk::<2>().ok_or(bad.clone())?;
        *len = usize::from(u16::from_be_bytes(*raw));
        rest = tail;
    }
    for (block, len) in blocks.iter_mut().zip(lens).take(count) {
        if len == 0 || len > rest.len() {
            return Err(bad);
        }
        let (head, tail) = rest.split_at(len);
        *block = head;
        rest = tail;
    }
    if rest.is_empty() {
        return Err(bad);
    }
    Ok(((blocks, count), rest))
}

pub fn write_redundant(blocks: &[&[u8]], out: &mut Vec<u8>) {
    if blocks.is_empty() {
        return;
    }
    out.push(blocks.len() as u8);
    for block in blocks {
        out.extend_from_slice(&(block.len() as u16).to_be_bytes());
    }
    for block in blocks {
        out.extend_from_slice(block);
    }
}

pub fn is_audio_datagram(bytes: &[u8]) -> bool {
    matches!(bytes, [version, track, ..]
        if *version == ObjectHeader::VERSION
            && (*track == Track::Audio.id() || *track == Track::Voice.id()))
}

pub fn object_header(track: Track, seq: u32, payload_len: u16, epoch_hint: u16) -> ObjectHeader {
    ObjectHeader {
        track,
        flags: ObjectHeader::LAST_OBJECT,
        group: seq,
        object: 0,
        object_count: 1,
        payload_len,
        epoch_hint,
    }
}
