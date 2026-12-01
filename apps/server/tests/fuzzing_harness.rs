#![cfg(feature = "fuzzing")]

use coroom_server::fuzzing::Harness;
use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::codec;
use coroom_transport::proto::relay::Frame;
use coroom_transport::proto::signal::SignalMessage;
use http::Method;

#[test]
fn the_harness_serves_routes_and_signalling_without_sockets() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let harness = Harness::new(dir.path()).expect("harness");
    assert!(!harness.admin_token().is_empty(), "admin session");
    let (status, _) = harness.request(&Method::GET, "/api/v1/me", Some(harness.admin_token()), b"");
    assert_eq!(status, 200);
    let (status, _) = harness.request(&Method::GET, "/api/v1/me", Some("00ff"), b"");
    assert_eq!(status, 401);
    let create = codec::encode(&SignalMessage::CreateRoom {
        identity_pk: [1; 32],
        name: "Room".to_owned(),
    })
    .expect("encode");
    let replies = harness.signal(true, &create);
    assert!(
        replies
            .iter()
            .any(|message| matches!(message, SignalMessage::RoomCreated { .. })),
        "{replies:?}"
    );
    assert_eq!(harness.open_rooms(), 0, "the room closes with the session");
    let replies = harness.signal(false, &create);
    assert!(
        matches!(replies.first(), Some(SignalMessage::Error { .. })),
        "{replies:?}"
    );

    assert!(!harness.relay_frame(0, &[0x40, 1, 2, 3]));
    assert!(harness.relay_frame(0, &[0x30, 0, 0, 0, 1, 0x40]));
    harness.relay_bind(0, false);
    harness.relay_bind(1, true);
    assert_eq!(harness.relay_bound(), 2);
    assert!(harness.relay_frame(0, &[0x30, 0, 0, 0, 1, 0x40, 0x41]));
    let forged = Frame::Bind {
        version: PROTOCOL_VERSION,
        token_id: [7; 16],
        cookie: [0; 16],
        mac: [0; 16],
    };
    harness.relay_frame(2, &forged.encode());
    assert_eq!(harness.relay_bound(), 2);
}
