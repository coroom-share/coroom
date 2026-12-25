use coroom_session::remote::Trouble;

use super::*;

#[test]
fn events_are_tagged_snake_case_json() {
    let json = serde_json::to_value(UiEvent::ServerStatus {
        online: true,
        rtt_ms: Some(12.5),
    })
    .expect("json");
    assert_eq!(
        json,
        serde_json::json!({"type": "server_status", "online": true, "rtt_ms": 12.5})
    );
    let json = serde_json::to_value(UiEvent::ChatCleared).expect("json");
    assert_eq!(json, serde_json::json!({"type": "chat_cleared"}));
    let json = serde_json::to_value(UiEvent::PadState {
        slot: 2,
        pad: Some("Example gamepad".to_owned()),
        connected: 1,
        raw: Some(false),
        host: Some("failed"),
        note: None,
    })
    .expect("json");
    assert_eq!(
        json,
        serde_json::json!({
            "type": "pad_state",
            "slot": 2,
            "pad": "Example gamepad",
            "connected": 1,
            "raw": false,
            "host": "failed",
            "note": null
        })
    );
}

#[test]
fn lobby_signals_reach_the_interface_and_the_rest_stays_out() {
    let invited = from_lobby(LobbyEvent::Signal(SignalMessage::Invited {
        from_user: 2,
        from_name: "Bea".to_owned(),
        code: "K7Q2MZ".to_owned(),
    }));
    assert_eq!(
        invited,
        Some(UiEvent::Invited {
            from_user: 2,
            from_name: "Bea".to_owned(),
            code: "K7Q2MZ".to_owned(),
        })
    );
    let own = from_lobby(LobbyEvent::Signal(SignalMessage::OwnRooms {
        rooms: vec![OwnRoom {
            code: "K7Q2MZ".to_owned(),
            device: "Example device".to_owned(),
        }],
    }))
    .expect("own rooms");
    assert_eq!(
        serde_json::to_value(own).expect("json"),
        serde_json::json!({
            "type": "own_rooms",
            "rooms": [{"code": "K7Q2MZ", "device": "Example device"}],
        })
    );
    assert_eq!(
        from_lobby(LobbyEvent::SendFailed(None)),
        Some(UiEvent::JoinRequestFailed { message: None })
    );
    assert_eq!(
        from_lobby(LobbyEvent::Signal(SignalMessage::JoinRequest {
            to_user: 3
        })),
        None
    );
}

#[test]
fn session_events_become_interface_events_and_host_ones_stay_out() {
    use coroom_session::remote::{ChatAuthor, ChatLine, RoomMember};
    let line = ChatLine {
        author: ChatAuthor {
            guest: 0,
            leaf: 1,
            name: "Bea".to_owned(),
        },
        text: "hello".to_owned(),
        at_unix_ms: 1_700_000_000_000,
        own: false,
        image: None,
    };
    let chat = Chat {
        guest: 0,
        name: "Bea".to_owned(),
        text: "hello".to_owned(),
        at_unix_ms: 1_700_000_000_000,
        own: false,
        image: None,
    };
    assert_eq!(
        from_session(&SessionEvent::ChatMessage(line.clone())),
        Some(UiEvent::Chat(chat.clone()))
    );
    assert_eq!(
        from_session(&SessionEvent::ChatHistory {
            messages: vec![line]
        }),
        Some(UiEvent::ChatHistory {
            messages: vec![chat]
        })
    );
    let members = vec![RoomMember {
        guest: 2,
        leaf: 3,
        name: "Ana".to_owned(),
        user: 7,
        avatar: Some(9),
        you: true,
    }];
    assert_eq!(
        from_session(&SessionEvent::Members(members)),
        Some(UiEvent::Members {
            members: vec![Member {
                guest: 2,
                user: 7,
                name: "Ana".to_owned(),
                avatar: Some(9),
                you: true,
            }]
        })
    );
    assert_eq!(
        from_session(&SessionEvent::Reconnecting {
            attempt: 2,
            of: 5,
            retry_in: std::time::Duration::from_millis(1500),
            reason: "timeout".to_owned(),
        }),
        Some(UiEvent::Reconnecting {
            attempt: 2,
            of: 5,
            retry_in_ms: 1500,
            reason: "timeout".to_owned(),
        })
    );
    assert_eq!(
        from_session(&SessionEvent::Reconnected {
            path: Path::Relayed
        }),
        Some(UiEvent::Reconnected { relayed: true })
    );
    assert_eq!(
        from_session(&SessionEvent::Trouble {
            trouble: Trouble::NoVideo,
            active: true,
        }),
        Some(UiEvent::Trouble {
            kind: "no_video",
            active: true,
        })
    );
    assert_eq!(
        from_session(&SessionEvent::Trouble {
            trouble: Trouble::AudioDeviceLost {
                output: true,
                fell_back: true,
            },
            active: true,
        }),
        Some(UiEvent::Trouble {
            kind: "audio_device_lost",
            active: false,
        })
    );
    assert_eq!(
        from_session(&SessionEvent::Trouble {
            trouble: Trouble::EncoderStopped,
            active: true,
        }),
        None
    );
    assert_eq!(
        from_session(&SessionEvent::Ended(None)),
        Some(UiEvent::Ended { error: None })
    );
    assert_eq!(from_session(&SessionEvent::HandoffOffered), None);
}
