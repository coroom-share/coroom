use std::fmt;

use serde::{Deserialize, Serialize};

use super::{MAX_EVENTS, MAX_PRESSED_KEYS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputWireError {
    Truncated,
    NotInput,
    UnsupportedVersion(u8),
    BadFrameLength(usize),
    TooManyEvents(usize),
    TooManyKeys(usize),
    Pad(String),
    Postcard(String),
}

impl fmt::Display for InputWireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputWireError::Truncated => f.write_str("truncated input message"),
            InputWireError::NotInput => f.write_str("not an input datagram"),
            InputWireError::UnsupportedVersion(version) => {
                write!(f, "unsupported input stream version: {version}")
            }
            InputWireError::BadFrameLength(len) => write!(f, "invalid {len}-byte input frame"),
            InputWireError::TooManyEvents(count) => write!(
                f,
                "{count} events in one input message (at most {MAX_EVENTS})"
            ),
            InputWireError::TooManyKeys(count) => write!(
                f,
                "{count} pressed keys in the state (at most {MAX_PRESSED_KEYS})"
            ),
            InputWireError::Pad(what) => write!(f, "raw gamepad: {what}"),
            InputWireError::Postcard(err) => write!(f, "invalid input message: {err}"),
        }
    }
}

impl std::error::Error for InputWireError {}

pub(super) fn postcard_error(err: postcard::Error) -> InputWireError {
    InputWireError::Postcard(err.to_string())
}

pub(super) fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, InputWireError> {
    postcard::to_stdvec(value).map_err(postcard_error)
}

pub(super) fn decode<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, InputWireError> {
    let (value, rest) = postcard::take_from_bytes(bytes).map_err(postcard_error)?;
    if !rest.is_empty() {
        return Err(InputWireError::Postcard(format!(
            "{} trailing bytes after the message",
            rest.len()
        )));
    }
    Ok(value)
}
