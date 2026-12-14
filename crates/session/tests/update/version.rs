use coroom_session::transport::TransportError;
use coroom_session::transport::proto::signal::ErrorCode;
use coroom_session::update::{ProtocolGap, due, is_protocol_rejection, protocol_gap_with};

#[test]
fn checks_are_due_once_per_interval() {
    let day = 24 * 3600;
    assert!(due(None, 1_000, 24));
    assert!(!due(Some(1_000), 1_000 + day - 1, 24));
    assert!(due(Some(1_000), 1_000 + day, 24));
    assert!(!due(Some(1_000), 1_000 + 2 * day, 168));
    assert!(due(Some(5_000), 1_000, 24), "clock moved backwards");
}

#[test]
fn protocol_gaps_say_who_is_behind() {
    assert_eq!(
        protocol_gap_with(23, 22),
        Some(ProtocolGap::ClientOlder {
            server: 23,
            client: 22
        })
    );
    assert_eq!(
        protocol_gap_with(21, 22),
        Some(ProtocolGap::ServerOlder {
            server: 21,
            client: 22
        })
    );
    assert_eq!(protocol_gap_with(22, 22), None);
    assert_eq!(protocol_gap_with(0, 22), None, "not reported");
    assert!(is_protocol_rejection(&TransportError::Rejected {
        code: ErrorCode::ProtocolVersion,
        message: String::new(),
    }));
    assert!(!is_protocol_rejection(&TransportError::Closed));
}
