use std::fmt;
use std::time::Duration;

use coroom_transport::proto::control::CHAT_TEXT_MAX_CHARS;

use super::image::{CHAT_IMAGE_RATE, CHAT_IMAGE_RATE_BYTES, CHAT_IMAGE_RATE_WINDOW};
use super::{CHAT_RATE_MESSAGES, CHAT_RATE_WINDOW};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatError {
    Empty,
    TooLong { chars: usize },
    ControlCharacters,
    TooFast { wait_secs: u64 },
    Opening,
    NoHost,
    NoKeys,
    Ended,
    ImageTooLarge { bytes: usize },
    ImageInvalid,
    TooManyImages { wait_secs: u64 },
    Failed(String),
}

impl ChatError {
    pub fn too_fast(wait: Duration) -> ChatError {
        ChatError::TooFast {
            wait_secs: wait_secs(wait),
        }
    }

    pub fn too_many_images(wait: Duration) -> ChatError {
        ChatError::TooManyImages {
            wait_secs: wait_secs(wait),
        }
    }
}

fn wait_secs(wait: Duration) -> u64 {
    wait.as_secs_f64().ceil().max(1.0) as u64
}

impl fmt::Display for ChatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatError::Empty => f.write_str("The message is empty."),
            ChatError::TooLong { chars } => write!(
                f,
                "The message is too long: at most {CHAT_TEXT_MAX_CHARS} characters (it has {chars})."
            ),
            ChatError::ControlCharacters => {
                f.write_str("The message can only contain text: it has control characters.")
            }
            ChatError::TooFast { wait_secs } => write!(
                f,
                "You are going too fast: wait {wait_secs} s before sending another message (at \
                 most {CHAT_RATE_MESSAGES} every {} s).",
                CHAT_RATE_WINDOW.as_secs()
            ),
            ChatError::Opening => {
                f.write_str("The chat is not available yet: the room is opening.")
            }
            ChatError::NoHost => f.write_str(
                "The chat is not available yet: waiting for the connection to the host.",
            ),
            ChatError::NoKeys => {
                f.write_str("The chat is not available yet: the room keys are missing.")
            }
            ChatError::Ended => f.write_str("The session has ended."),
            ChatError::ImageTooLarge { bytes } => write!(
                f,
                "The image is too large to send ({} KB).",
                bytes.div_ceil(1024)
            ),
            ChatError::ImageInvalid => f.write_str("That is not an image that can be sent."),
            ChatError::TooManyImages { wait_secs } => write!(
                f,
                "Too many images: wait {wait_secs} s before sending another (at most \
                 {CHAT_IMAGE_RATE} and {} MiB every {} s).",
                CHAT_IMAGE_RATE_BYTES >> 20,
                CHAT_IMAGE_RATE_WINDOW.as_secs()
            ),
            ChatError::Failed(why) => write!(f, "Could not send the message: {why}."),
        }
    }
}

impl std::error::Error for ChatError {}
