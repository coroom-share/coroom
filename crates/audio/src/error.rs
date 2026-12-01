use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    DeviceLost,
    BufferTooSmall { needed: usize, available: usize },
    Unsupported(String),
    NoSuchDevice(String),
    Stopped,
    Codec(String),
    Backend(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AudioError::DeviceLost => f.write_str("the audio device no longer exists"),
            AudioError::BufferTooSmall { needed, available } => write!(
                f,
                "audio buffer too small: {needed} samples needed and {available} available"
            ),
            AudioError::Unsupported(what) => write!(f, "audio unavailable: {what}"),
            AudioError::NoSuchDevice(name) => {
                write!(f, "there is no audio device called \"{name}\"")
            }
            AudioError::Stopped => f.write_str("the audio stream is not running"),
            AudioError::Codec(what) => write!(f, "Opus error: {what}"),
            AudioError::Backend(what) => write!(f, "audio backend error: {what}"),
        }
    }
}

impl std::error::Error for AudioError {}
