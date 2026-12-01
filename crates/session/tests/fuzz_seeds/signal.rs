use std::net::SocketAddr;

use coroom_session::transport::proto::PROTOCOL_VERSION;
use coroom_session::transport::proto::relay::{ErrorCode as RelayError, Frame as RelayFrame};
use coroom_session::transport::proto::signal::SignalMessage;

use crate::common::{Seeds, chunks, frame, prefixed};

pub fn signal(seeds: &mut Seeds, key_package: &[u8], commit: &[u8]) {
    let addr: SocketAddr = "198.51.100.7:4433".parse().expect("address");
    let signal = [
        SignalMessage::Auth {
            protocol_version: PROTOCOL_VERSION,
            token: "change-me".to_owned(),
            device_pk: [0; 32],
        },
        SignalMessage::CreateRoom {
            identity_pk: [1; 32],
            name: "Test room".to_owned(),
        },
        SignalMessage::JoinRoom {
            code: "K7Q2MZ".to_owned(),
            identity_pk: [2; 32],
            key_package: key_package.to_vec(),
        },
        SignalMessage::Candidates {
            from_peer: 0,
            to_peer: 1,
            addrs: vec![addr],
        },
        SignalMessage::Mls {
            from_peer: 0,
            to_peer: Some(1),
            payload: prefixed(&[1], commit),
        },
        SignalMessage::Kick { peer_id: 1 },
        SignalMessage::Invite {
            to_user: 2,
            code: "K7Q2MZ".to_owned(),
        },
    ];
    let frames: Vec<Vec<u8>> = signal.iter().map(frame).collect();
    seeds.write(
        "proto_signal",
        "messages",
        &chunks(frames.iter().map(Vec::as_slice)),
    );
    seeds.write("server_signal", "create-room", &prefixed(&[1], &frames[1]));
    let mut session = vec![1];
    for message in &frames[1..] {
        session.extend_from_slice(message);
    }
    seeds.write("server_signal", "session", &session);
    seeds.write("server_signal", "no-auth", &prefixed(&[0], &frames[1]));
    seeds.write("server_signal", "raw-auth", &prefixed(&[0], &frames[0]));
}

pub fn relay(seeds: &mut Seeds) {
    let relay = [
        RelayFrame::Allocate {
            version: PROTOCOL_VERSION,
            token_id: [3; 16],
        },
        RelayFrame::Challenge {
            token_id: [3; 16],
            cookie: [4; 16],
        },
        RelayFrame::Bind {
            version: PROTOCOL_VERSION,
            token_id: [3; 16],
            cookie: [4; 16],
            mac: [5; 16],
        },
        RelayFrame::Bound {
            cookie: [4; 16],
            peer: 1,
            lifetime_s: 40,
            mac: [6; 16],
        },
        RelayFrame::Error(RelayError::NotBound),
        RelayFrame::Data {
            peer: 1,
            packet: &[0x40, 0xAA, 0xBB, 0xCC],
        },
        RelayFrame::Refresh,
        RelayFrame::Refreshed,
    ];
    let names = [
        "allocate",
        "challenge",
        "bind",
        "bound",
        "error",
        "data",
        "refresh",
        "refreshed",
    ];
    for (frame, name) in relay.iter().zip(names) {
        seeds.write("proto_relay", name, &frame.encode());
    }
    let data_to = |peer: u32| {
        RelayFrame::Data {
            peer,
            packet: &[0x40; 64],
        }
        .encode()
    };
    let mut session = vec![0x00, 0x11];
    for (op, frame) in [
        (0x02, data_to(1)),
        (0x12, data_to(0)),
        (0x12, RelayFrame::Refresh.encode()),
        (0x22, data_to(0)),
        (0x02, vec![0x40, 1, 2, 3]),
    ] {
        session.push(op);
        session.extend_from_slice(&chunks([frame.as_slice()]));
    }
    seeds.write("server_relay", "session", &session);
}
