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
        let path = || crate::logging::log_path().display().to_string();
        match self {
            RoomError::Config(_) => t!("error-server-settings").to_owned(),
            RoomError::Identity(_) => t!("error-identity", path = path()),
            RoomError::NoEncoder { .. } => t!("error-no-encoder").to_owned(),
            RoomError::Capture(CaptureError::PermissionDenied) => {
                t!("error-capture-denied").to_owned()
            }
            RoomError::Capture(CaptureError::TargetLost) => t!("error-capture-lost").to_owned(),
            RoomError::Capture(CaptureError::Unsupported(_)) => {
                t!("error-capture-unsupported", path = path())
            }
            RoomError::Capture(CaptureError::Backend(_)) | RoomError::TestSource(_) => {
                t!("error-unknown", path = path())
            }
            RoomError::Session(err) => session_text(err),
        }
    }
}

pub fn session_text(err: &SessionError) -> String {
    let path = || crate::logging::log_path().display().to_string();
    match err.kind() {
        ErrorKind::Network => t!("error-server-unreachable").to_owned(),
        ErrorKind::Rejected => t!("error-server-rejected").to_owned(),
        ErrorKind::Media => t!("error-media", path = path()),
        ErrorKind::Encryption => t!("error-encryption", path = path()),
        ErrorKind::Chat => match err {
            SessionError::Chat(err) => chat_text(err),
            _ => t!("error-unknown", path = path()),
        },
        ErrorKind::Removed | ErrorKind::RoomClosed | ErrorKind::Internal => {
            t!("error-unknown", path = path())
        }
    }
}

pub fn chat_text(err: &ChatError) -> String {
    match err {
        ChatError::Empty => t!("chat-error-empty").to_owned(),
        ChatError::TooLong { chars } => {
            t!(
                "chat-error-too-long",
                max = CHAT_TEXT_MAX_CHARS,
                chars = chars
            )
        }
        ChatError::ControlCharacters => t!("chat-error-control").to_owned(),
        ChatError::TooFast { wait_secs } => t!("chat-error-too-fast", wait = wait_secs),
        ChatError::Opening => t!("chat-error-opening").to_owned(),
        ChatError::NoHost => t!("chat-error-no-host").to_owned(),
        ChatError::NoKeys => t!("chat-still-not-available").to_owned(),
        ChatError::Ended => t!("chat-error-ended").to_owned(),
        ChatError::Failed(_) => {
            t!(
                "chat-error-failed",
                path = crate::logging::log_path().display().to_string()
            )
        }
    }
}

pub fn relay_text(problem: &RelayProblem) -> String {
    let path = || crate::logging::log_path().display().to_string();
    match problem {
        RelayProblem::Disabled => t!("error-relay-disabled").to_owned(),
        RelayProblem::QuotaExceeded(_) => t!("error-relay-quota").to_owned(),
        RelayProblem::Unusable(_) => t!("error-relay-unusable", path = path()),
        RelayProblem::Stopped(_) => t!("error-relay-stopped", path = path()),
    }
}
