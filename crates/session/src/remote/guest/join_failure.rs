use std::fmt;

use coroom_transport::TransportError;
use coroom_transport::proto::signal::ErrorCode;

use crate::SessionError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinFailure {
    NoRoom,
    Full,
    ServerSilent,
    IdentityChanged,
}

impl fmt::Display for JoinFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            JoinFailure::NoRoom => "there is no room with that code",
            JoinFailure::Full => "the room is full",
            JoinFailure::ServerSilent => "the server is not answering",
            JoinFailure::IdentityChanged => "the server's identity changed",
        })
    }
}

pub(super) fn refused(code: ErrorCode, message: String) -> SessionError {
    match code {
        ErrorCode::RoomNotFound | ErrorCode::RoomClosed => SessionError::Join(JoinFailure::NoRoom),
        ErrorCode::RoomFull => SessionError::Join(JoinFailure::Full),
        _ => SessionError::Rejected(message),
    }
}

pub(super) fn unreachable(err: TransportError) -> SessionError {
    if err.is_certificate_rejected() {
        SessionError::Join(JoinFailure::IdentityChanged)
    } else {
        tracing::info!(error = %err, "the server is not answering");
        SessionError::Join(JoinFailure::ServerSilent)
    }
}

#[cfg(test)]
mod tests;
