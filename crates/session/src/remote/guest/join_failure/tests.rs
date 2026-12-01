use coroom_transport::TransportError;
use coroom_transport::proto::signal::ErrorCode;

use super::*;
use crate::ErrorKind;

#[test]
fn the_server_codes_of_a_join_become_typed_failures() {
    let join = |code| refused(code, "raw text".into());
    assert_eq!(
        join(ErrorCode::RoomNotFound),
        SessionError::Join(JoinFailure::NoRoom)
    );
    assert_eq!(
        join(ErrorCode::RoomClosed),
        SessionError::Join(JoinFailure::NoRoom)
    );
    assert_eq!(
        join(ErrorCode::RoomFull),
        SessionError::Join(JoinFailure::Full)
    );
    assert_eq!(
        join(ErrorCode::Unauthorized),
        SessionError::Rejected("raw text".into())
    );
}

#[test]
fn a_rejected_certificate_means_the_identity_changed() {
    assert_eq!(
        unreachable(TransportError::Tls("pinned key differs".into())),
        SessionError::Join(JoinFailure::IdentityChanged)
    );
    assert_eq!(
        unreachable(TransportError::Unreachable),
        SessionError::Join(JoinFailure::ServerSilent)
    );
}

#[test]
fn join_failures_keep_a_kind_for_older_screens() {
    assert_eq!(
        SessionError::Join(JoinFailure::Full).kind(),
        ErrorKind::Rejected
    );
    assert_eq!(
        SessionError::Join(JoinFailure::ServerSilent).kind(),
        ErrorKind::Network
    );
}
