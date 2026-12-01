use std::time::Instant;

use coroom_transport::proto::signal::{ErrorCode, OwnRoom, SignalMessage};

use super::{COMPUTER, block_on, drain, session, session_on};
use crate::relay::Relay;
use crate::signal::{Hub, HubConfig, JOIN_FAILURE_WINDOW, MAX_JOIN_FAILURES};

fn created_code(created: &[SignalMessage]) -> String {
    let Some(SignalMessage::RoomCreated { code }) = created.first().cloned() else {
        panic!("no code: {created:?}");
    };
    code
}

#[test]
fn the_same_account_sees_and_joins_its_rooms_on_other_devices() {
    let hub = Hub::new(HubConfig::new(8), Relay::new());
    let (pc, mut pc_rx) = session_on(&hub, 1, COMPUTER);
    let (phone, mut phone_rx) = session_on(&hub, 1, "Example phone");
    let created = block_on(hub.create_room(pc, [1; 32], "room")).expect("room created");
    let code = created_code(&created);
    let room = OwnRoom {
        code: code.clone(),
        device: COMPUTER.to_owned(),
    };
    assert_eq!(
        drain(&mut phone_rx),
        [SignalMessage::OwnRooms {
            rooms: vec![room.clone()]
        }]
    );
    assert_eq!(
        drain(&mut pc_rx),
        [SignalMessage::OwnRooms { rooms: Vec::new() }]
    );

    assert!(hub.join_room(phone, &code, [2; 32], vec![1]).is_ok());
    let joined = drain(&mut pc_rx);
    assert!(
        matches!(
            joined.as_slice(),
            [SignalMessage::PeerJoined { device: Some(device), .. }]
                if device == "Example phone"
        ),
        "{joined:?}"
    );
    let (friend, _friend_rx) = session_on(&hub, 2, "Example laptop");
    assert!(hub.join_room(friend, &code, [3; 32], vec![1]).is_ok());
    let joined = drain(&mut pc_rx);
    assert!(
        matches!(
            joined.as_slice(),
            [SignalMessage::PeerJoined { device: None, .. }]
        ),
        "{joined:?}"
    );

    let (laptop, _laptop_rx) = session_on(&hub, 1, "Laptop");
    let newer = block_on(hub.create_room(laptop, [4; 32], "room")).expect("another room");
    let newer = created_code(&newer);
    let hosted = hub
        .inner
        .lock()
        .ok()
        .and_then(|inner| inner.hosted_room(1).map(|room| room.code.clone()));
    assert_eq!(hosted.as_deref(), Some(newer.as_str()));

    drain(&mut phone_rx);
    hub.leave(pc);
    let after = drain(&mut phone_rx);
    assert!(
        after.contains(&SignalMessage::OwnRooms {
            rooms: vec![OwnRoom {
                code: newer,
                device: "Laptop".to_owned(),
            }]
        }),
        "{after:?}"
    );
}

#[test]
fn guessing_room_codes_is_rate_limited_per_account() {
    let hub = Hub::new(HubConfig::new(8), Relay::new());
    let host = session(&hub, Some(1));
    let created = block_on(hub.create_room(host, [1; 32], "room")).expect("room created");
    let code = created_code(&created);
    let wrong = if code == "AAAAAA" { "BBBBBB" } else { "AAAAAA" };
    let guesser = session(&hub, Some(2));
    for _ in 0..MAX_JOIN_FAILURES {
        let err = hub
            .join_room(guesser, wrong, [2; 32], vec![1])
            .expect_err("does not exist");
        assert_eq!(err.0, ErrorCode::RoomNotFound);
        assert!(err.1.contains("does not exist"), "{}", err.1);
    }
    let again = session(&hub, Some(2));
    let err = hub
        .join_room(again, &code, [2; 32], vec![1])
        .expect_err("limited");
    assert!(err.1.contains("too many"), "{}", err.1);
    let other = session(&hub, Some(3));
    let err = hub
        .join_room(other, wrong, [3; 32], vec![1])
        .expect_err("does not exist");
    assert!(err.1.contains("does not exist"), "{}", err.1);
    if let Ok(mut inner) = hub.inner.lock() {
        let past = Instant::now()
            .checked_sub(JOIN_FAILURE_WINDOW)
            .expect("clock");
        for failures in inner.join_failures.values_mut() {
            for at in failures.iter_mut() {
                *at = past;
            }
        }
    }
    assert!(hub.join_room(again, &code, [2; 32], vec![1]).is_ok());
}
