use std::fmt;

use super::{ChatImageFailure, ChatImageState};

impl fmt::Display for ChatImageFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ChatImageFailure::Send => "it could not be sent",
            ChatImageFailure::Fetch => "it could not be received",
            ChatImageFailure::Invalid => "what arrived is not the image that was announced",
        })
    }
}

impl fmt::Display for ChatImageState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatImageState::Sending { sent, total } => {
                write!(f, "sending, {} of {} KB", sent / 1024, total.div_ceil(1024))
            }
            ChatImageState::Waiting => f.write_str("not downloaded yet"),
            ChatImageState::Fetching { received, total } => write!(
                f,
                "receiving, {} of {} KB",
                received / 1024,
                total.div_ceil(1024)
            ),
            ChatImageState::Ready => f.write_str("ready"),
            ChatImageState::Failed(failure) => write!(f, "failed, {failure}"),
            ChatImageState::Gone => f.write_str("no longer available"),
        }
    }
}
