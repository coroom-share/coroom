use std::fmt;

use crate::remote::JoinFailure;
use crate::remote::chat::ChatError;
use crate::{GuestId, SessionState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    InvalidTransition {
        from: SessionState,
        to: SessionState,
    },
    HostOnly,
    GuestOnly,
    UnknownGuest(GuestId),
    Media(String),
    Network(String),
    Rejected(String),
    Crypto(String),
    Removed,
    RoomClosed,
    InvalidPermissions(String),
    Chat(ChatError),
    Join(JoinFailure),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::InvalidTransition { from, to } => {
                write!(f, "invalid session transition: {from:?} → {to:?}")
            }
            SessionError::HostOnly => f.write_str("only the host can do this"),
            SessionError::GuestOnly => f.write_str("only a guest can do this"),
            SessionError::UnknownGuest(id) => write!(f, "guest {} is not in the room", id.0),
            SessionError::Media(what) => write!(f, "media error: {what}"),
            SessionError::Network(what) => write!(f, "network error: {what}"),
            SessionError::Rejected(what) => write!(f, "the server rejected it: {what}"),
            SessionError::Crypto(what) => write!(f, "encryption error: {what}"),
            SessionError::Removed => f.write_str("the host removed you from the room"),
            SessionError::RoomClosed => f.write_str("the host closed the room"),
            SessionError::InvalidPermissions(what) => write!(f, "invalid permissions: {what}"),
            SessionError::Chat(why) => write!(f, "{why}"),
            SessionError::Join(why) => write!(f, "could not join: {why}"),
        }
    }
}

impl std::error::Error for SessionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    Network,
    Rejected,
    Media,
    Encryption,
    Removed,
    RoomClosed,
    Chat,
    Internal,
}

impl SessionError {
    pub fn kind(&self) -> ErrorKind {
        match self {
            SessionError::Network(_) => ErrorKind::Network,
            SessionError::Rejected(_) => ErrorKind::Rejected,
            SessionError::Media(_) => ErrorKind::Media,
            SessionError::Crypto(_) => ErrorKind::Encryption,
            SessionError::Removed => ErrorKind::Removed,
            SessionError::RoomClosed => ErrorKind::RoomClosed,
            SessionError::Chat(_) => ErrorKind::Chat,
            SessionError::Join(JoinFailure::NoRoom | JoinFailure::Full) => ErrorKind::Rejected,
            SessionError::Join(JoinFailure::ServerSilent | JoinFailure::IdentityChanged) => {
                ErrorKind::Network
            }
            SessionError::InvalidTransition { .. }
            | SessionError::HostOnly
            | SessionError::GuestOnly
            | SessionError::UnknownGuest(_)
            | SessionError::InvalidPermissions(_) => ErrorKind::Internal,
        }
    }
}
