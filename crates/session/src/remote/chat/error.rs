use std::fmt;
use std::time::Duration;

use coroom_transport::proto::control::CHAT_TEXT_MAX_CHARS;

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
    Failed(String),
}

impl ChatError {
    pub fn too_fast(wait: Duration) -> ChatError {
        ChatError::TooFast {
            wait_secs: wait.as_secs_f64().ceil().max(1.0) as u64,
        }
    }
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
            ChatError::Failed(why) => write!(f, "Could not send the message: {why}."),
        }
    }
}

impl std::error::Error for ChatError {}
