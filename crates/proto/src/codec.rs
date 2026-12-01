use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;

pub const PREFIX_LEN: usize = 4;

pub const MAX_MESSAGE_LEN: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    Postcard(String),
    TooLarge(usize),
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodecError::Postcard(err) => write!(f, "invalid message: {err}"),
            CodecError::TooLarge(len) => write!(
                f,
                "{len}-byte message, the maximum is {MAX_MESSAGE_LEN} bytes"
            ),
        }
    }
}

impl std::error::Error for CodecError {}

fn postcard_error(err: postcard::Error) -> CodecError {
    CodecError::Postcard(err.to_string())
}

pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, CodecError> {
    let mut out = postcard::to_extend(message, vec![0; PREFIX_LEN]).map_err(postcard_error)?;
    let body = out.len() - PREFIX_LEN;
    let len = u32::try_from(body)
        .ok()
        .filter(|_| body <= MAX_MESSAGE_LEN)
        .ok_or(CodecError::TooLarge(body))?;
    out[..PREFIX_LEN].copy_from_slice(&len.to_be_bytes());
    Ok(out)
}

pub fn encode_body<T: Serialize>(message: &T) -> Result<Vec<u8>, CodecError> {
    let out = postcard::to_allocvec(message).map_err(postcard_error)?;
    if out.len() > MAX_MESSAGE_LEN {
        return Err(CodecError::TooLarge(out.len()));
    }
    Ok(out)
}

pub fn decode<T: DeserializeOwned>(body: &[u8]) -> Result<T, CodecError> {
    let (message, rest) = postcard::take_from_bytes(body).map_err(postcard_error)?;
    if !rest.is_empty() {
        return Err(CodecError::Postcard(format!(
            "{} trailing bytes after the message",
            rest.len()
        )));
    }
    Ok(message)
}

pub fn body_len(prefix: [u8; PREFIX_LEN]) -> Result<usize, CodecError> {
    body_len_within(prefix, MAX_MESSAGE_LEN)
}

pub fn body_len_within(prefix: [u8; PREFIX_LEN], max: usize) -> Result<usize, CodecError> {
    let len = u32::from_be_bytes(prefix) as usize;
    if len > max.min(MAX_MESSAGE_LEN) {
        return Err(CodecError::TooLarge(len));
    }
    Ok(len)
}

#[derive(Debug)]
pub struct FrameBuffer {
    buffer: Vec<u8>,
    max: usize,
}

impl Default for FrameBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameBuffer {
    pub fn new() -> Self {
        Self::with_max(MAX_MESSAGE_LEN)
    }

    pub fn with_max(max: usize) -> Self {
        Self {
            buffer: Vec::new(),
            max: max.min(MAX_MESSAGE_LEN),
        }
    }

    pub fn max(&self) -> usize {
        self.max
    }

    pub fn extend(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    pub fn pending(&self) -> usize {
        self.buffer.len()
    }

    pub fn next_body(&mut self) -> Result<Option<Vec<u8>>, CodecError> {
        let Some((prefix, rest)) = self.buffer.split_first_chunk::<PREFIX_LEN>() else {
            return Ok(None);
        };
        let len = body_len_within(*prefix, self.max)?;
        let Some(body) = rest.get(..len).map(<[u8]>::to_vec) else {
            return Ok(None);
        };
        self.buffer.drain(..PREFIX_LEN + len);
        Ok(Some(body))
    }

    pub fn next_message<T: DeserializeOwned>(&mut self) -> Result<Option<T>, CodecError> {
        self.next_body()?.map(|body| decode(&body)).transpose()
    }
}
