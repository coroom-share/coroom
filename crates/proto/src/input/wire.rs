use super::{
    DATAGRAM_HEADER_LEN, InputWireError, MAX_STREAM_FRAME, STREAM_PREAMBLE_LEN, STREAM_VERSION,
};
use crate::media::{ObjectHeader, Track};

pub fn datagram_header(key_id: u32) -> [u8; DATAGRAM_HEADER_LEN] {
    let mut out = [0u8; DATAGRAM_HEADER_LEN];
    out[0] = ObjectHeader::VERSION;
    out[1] = Track::Input.id();
    out[4..].copy_from_slice(&key_id.to_be_bytes());
    out
}

pub fn is_input_datagram(bytes: &[u8]) -> bool {
    matches!(bytes, [version, track, ..] if *version == ObjectHeader::VERSION && *track == Track::Input.id())
}

pub fn parse_datagram(bytes: &[u8]) -> Result<(u32, &[u8]), InputWireError> {
    if !is_input_datagram(bytes) {
        return Err(if bytes.len() < 2 {
            InputWireError::Truncated
        } else {
            InputWireError::NotInput
        });
    }
    let Some(([_, _, _, _, key @ ..], body)) = bytes.split_first_chunk::<DATAGRAM_HEADER_LEN>()
    else {
        return Err(InputWireError::Truncated);
    };
    Ok((u32::from_be_bytes(*key), body))
}

pub fn stream_preamble(key_id: u32) -> [u8; STREAM_PREAMBLE_LEN] {
    let mut out = [0u8; STREAM_PREAMBLE_LEN];
    out[0] = STREAM_VERSION;
    out[1..].copy_from_slice(&key_id.to_be_bytes());
    out
}

pub fn parse_stream_preamble(bytes: [u8; STREAM_PREAMBLE_LEN]) -> Result<u32, InputWireError> {
    let [version, key @ ..] = bytes;
    if version != STREAM_VERSION {
        return Err(InputWireError::UnsupportedVersion(version));
    }
    Ok(u32::from_be_bytes(key))
}

pub fn stream_frame(sealed: &[u8]) -> Result<Vec<u8>, InputWireError> {
    let len = u16::try_from(sealed.len())
        .ok()
        .filter(|len| *len != 0 && usize::from(*len) <= MAX_STREAM_FRAME)
        .ok_or(InputWireError::BadFrameLength(sealed.len()))?;
    let mut out = Vec::with_capacity(2 + sealed.len());
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(sealed);
    Ok(out)
}

#[derive(Debug, Default)]
pub struct StreamFrames {
    buffer: Vec<u8>,
}

impl StreamFrames {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn extend(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    pub fn pending(&self) -> usize {
        self.buffer.len()
    }

    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, InputWireError> {
        let Some((prefix, rest)) = self.buffer.split_first_chunk::<2>() else {
            return Ok(None);
        };
        let len = usize::from(u16::from_be_bytes(*prefix));
        if len == 0 || len > MAX_STREAM_FRAME {
            return Err(InputWireError::BadFrameLength(len));
        }
        let Some(frame) = rest.get(..len).map(<[u8]>::to_vec) else {
            return Ok(None);
        };
        self.buffer.drain(..2 + len);
        Ok(Some(frame))
    }
}

pub const fn seq_after(a: u32, b: u32) -> bool {
    a != b && a.wrapping_sub(b) < 1 << 31
}
