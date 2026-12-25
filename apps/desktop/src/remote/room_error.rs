use std::fmt;

use coroom_session::capture::CaptureError;
use coroom_session::codec::{Backend, Codec};
use coroom_session::remote::ChatError;
use coroom_session::remote::RelayProblem;
use coroom_session::{ErrorKind, SessionError};
use coroom_transport::proto::control::CHAT_TEXT_MAX_CHARS;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomError {
    Config(String),
    Identity(String),
    NoEncoder {
        codec: Option<Codec>,
        backend: Option<Backend>,
    },
    Capture(CaptureError),
    TestSource(String),
    Session(SessionError),
}

impl fmt::Display for RoomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RoomError::Config(what) | RoomError::Identity(what) | RoomError::TestSource(what) => {
                f.write_str(what)
            }
            RoomError::NoEncoder { codec, backend } => write!(
                f,
                "this computer does not have that encoder ({} with {}); see `coroom doctor`",
                codec.map_or_else(|| "any codec".to_owned(), |c| c.to_string()),
                backend.map_or_else(|| "any backend".to_owned(), |b| b.to_string())
            ),
            RoomError::Capture(err) => write!(f, "cannot capture the screen: {err}"),
            RoomError::Session(err) => write!(f, "could not start the room: {err}"),
        }
    }
}

impl std::error::Error for RoomError {}

impl RoomError {
    pub fn user_text(&self) -> String {
        match self {
            RoomError::Config(_) => t!("error-server-settings").to_owned(),
            RoomError::Identity(_) => t!("error-identity").to_owned(),
            RoomError::NoEncoder { .. } => t!("error-no-encoder").to_owned(),
            RoomError::Capture(CaptureError::PermissionDenied) => {
                t!("error-capture-denied").to_owned()
            }
            RoomError::Capture(CaptureError::TargetLost) => t!("error-capture-lost").to_owned(),
            RoomError::Capture(CaptureError::Unsupported(_)) => {
                t!("error-capture-unsupported").to_owned()
            }
            RoomError::Capture(CaptureError::Backend(_)) | RoomError::TestSource(_) => {
                t!("error-unknown").to_owned()
            }
            RoomError::Session(err) => session_text(err),
        }
    }
}

pub fn session_text(err: &SessionError) -> String {
    match err.kind() {
        ErrorKind::Network => t!("error-server-unreachable").to_owned(),
        ErrorKind::Rejected => t!("error-server-rejected").to_owned(),
        ErrorKind::Media => t!("error-media").to_owned(),
        ErrorKind::Encryption => t!("error-encryption").to_owned(),
        ErrorKind::Chat => match err {
            SessionError::Chat(err) => chat_text(err),
            _ => t!("error-unknown").to_owned(),
        },
        ErrorKind::Removed | ErrorKind::RoomClosed | ErrorKind::Internal => {
            t!("error-unknown").to_owned()
        }
    }
}

pub fn chat_text(err: &ChatError) -> String {
    match err {
        ChatError::Empty => t!("chat-error-empty").to_owned(),
        ChatError::TooLong { .. } => {
            t!("chat-error-too-long", max = CHAT_TEXT_MAX_CHARS)
        }
        ChatError::ControlCharacters => t!("chat-error-control").to_owned(),
        ChatError::TooFast { wait_secs } => t!("chat-error-too-fast", wait = wait_secs),
        ChatError::Opening => t!("chat-error-opening").to_owned(),
        ChatError::NoHost => t!("chat-error-no-host").to_owned(),
        ChatError::NoKeys => t!("chat-still-not-available").to_owned(),
        ChatError::Ended => t!("chat-error-ended").to_owned(),
        ChatError::Failed(_) => t!("chat-error-failed").to_owned(),
        ChatError::ImageTooLarge { .. } => t!("chat-error-image-too-large").to_owned(),
        ChatError::ImageInvalid => t!("chat-error-image-invalid").to_owned(),
        ChatError::TooManyImages { wait_secs } => {
            t!("chat-error-too-many-images", wait = wait_secs)
        }
    }
}

pub fn relay_text(problem: &RelayProblem) -> String {
    match problem {
        RelayProblem::Disabled => t!("error-relay-disabled").to_owned(),
        RelayProblem::QuotaExceeded(_) => t!("error-relay-quota").to_owned(),
        RelayProblem::Unusable(_) => t!("error-relay-unusable").to_owned(),
        RelayProblem::Stopped(_) => t!("error-relay-stopped").to_owned(),
    }
}
