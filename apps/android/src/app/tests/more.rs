use super::*;

#[test]
fn room_settings_are_kept_and_room_calls_need_a_room() {
    let (_dir, app) = app();
    assert_eq!(
        call(&app, "set_touch_mode", r#"{"mode": "direct"}"#),
        json!({ "ok": null })
    );
    assert!(
        call(&app, "set_touch_mode", r#"{"mode": "otro"}"#)
            .get("error")
            .is_some()
    );
    assert_eq!(
        call(&app, "set_game_volume", r#"{"percent": 150}"#),
        json!({ "ok": null })
    );
    assert_eq!(
        call(&app, "set_mic_muted", r#"{"muted": true}"#),
        json!({ "error": crate::sentence::Sentence::new("error_unknown") })
    );
    assert_eq!(
        call(&app, "set_video_paused", r#"{"paused": true}"#),
        json!({ "error": crate::sentence::Sentence::new("error_unknown") })
    );
    assert_eq!(call(&app, "stats", ""), json!({ "ok": null }));
    assert!(
        call(&app, "join", r#"{"code": "  ", "muted": false}"#)
            .get("error")
            .is_some()
    );
    let decoders = r#"{"decoders": [{"name": "c2.ejemplo.avc.decoder", "mime": "video/avc",
        "hardware": true, "max_width": 1920, "max_height": 1080, "max_fps": 60}]}"#;
    assert_eq!(call(&app, "set_decoders", decoders), json!({ "ok": 1 }));
    let gestures = r#"{"touch_slop": 21.0, "tap_timeout_ms": 100,
        "long_press_timeout_ms": 400, "double_tap_timeout_ms": 300}"#;
    assert_eq!(
        call(&app, "set_touch_config", gestures),
        json!({ "ok": null })
    );
}

#[test]
fn an_earlier_room_only_stops_its_motors() {
    let (_dir, app) = app();
    *lock(&app.room) = 2;
    app.emit_from(1, UiEvent::Ended { error: None });
    app.emit_from(
        1,
        UiEvent::Rumble {
            device_id: 7,
            slot: 2,
            strong: 0,
            weak: 0,
        },
    );
    let event = app.next_event(Duration::ZERO).expect("the motors stop");
    assert!(event.contains("rumble"), "{event}");
    assert_eq!(app.next_event(Duration::ZERO), None);
    assert_eq!(*lock(&app.room), 2, "the room of now stays open");

    app.emit_from(
        2,
        UiEvent::MoveToRoom {
            code: "M4P9XB".to_owned(),
            host_name: "Bea".to_owned(),
        },
    );
    app.emit_from(2, UiEvent::ChatCleared);
    let event = app.next_event(Duration::ZERO).expect("the room moves");
    assert!(event.contains("move_to_room"), "{event}");
    assert_eq!(app.next_event(Duration::ZERO), None, "and says no more");
}

#[test]
fn images_need_a_room() {
    let (_dir, app) = app();
    for (method, args) in [
        ("retry_image", r#"{"key": 1}"#),
        ("remove_image", r#"{"key": 1}"#),
        ("fetch_image", r#"{"id": "1"}"#),
    ] {
        assert!(call(&app, method, args).get("error").is_some(), "{method}");
    }
    assert!(app.add_image(1, b"GIF89a").contains("error_unknown"));
    assert!(
        app.add_pixels(1, 1, 1, &mut [0; 4])
            .contains("error_unknown")
    );
    assert_eq!(app.open_image("1", 64, false), None);
    assert_eq!(app.next_frame(1, &mut [0; 4]), None);
    app.close_image(1);
    assert_eq!(app.image_bytes("1"), None);
}

#[test]
fn joining_without_an_account_ends_with_the_reason() {
    let (_dir, app) = app();
    assert_eq!(
        call(&app, "join", r#"{"code": "K7Q2MZ", "muted": false}"#),
        json!({ "ok": null })
    );
    let event = std::iter::from_fn(|| app.next_event(Duration::from_secs(10)))
        .map(|event| serde_json::from_str::<Value>(&event).expect("json"))
        .find(|event| event["type"] != json!("update"))
        .expect("event");
    assert_eq!(event["type"], json!("ended"));
    assert!(event["error"]["id"].is_string());
    assert!(app.guest().is_none());
}

#[test]
fn pads_are_remembered_between_rooms() {
    let (_dir, app) = app();
    let key = PadKey {
        vendor: 1,
        product: 2,
        name: "Example gamepad".to_owned(),
    };
    app.pad_added(7, key.clone());
    app.pad_added(7, key);
    assert_eq!(
        call(&app, "pads", "")["ok"].as_array().map(Vec::len),
        Some(1)
    );
    app.pad_removed(7);
    assert_eq!(call(&app, "pads", ""), json!({ "ok": [] }));
}

#[test]
fn events_queue_drops_the_oldest_when_full() {
    let (_dir, app) = app();
    for user in 0..(EVENT_QUEUE as u64 + 5) {
        app.emit(UiEvent::Presence { user, online: true });
    }
    let first = app.next_event(Duration::ZERO).expect("event");
    let first: Value = serde_json::from_str(&first).expect("json");
    assert_eq!(first["user"], json!(5));
    assert_eq!(first["type"], json!("presence"));
}

#[test]
fn a_lobby_without_an_account_reports_offline_and_stops() {
    let (_dir, app) = app();
    assert_eq!(call(&app, "lobby_start", ""), json!({ "ok": null }));
    let event = app.next_event(Duration::from_secs(10)).expect("event");
    let event: Value = serde_json::from_str(&event).expect("json");
    assert_eq!(
        event,
        json!({"type": "server_status", "online": false, "rtt_ms": null})
    );
    assert_eq!(call(&app, "lobby_stop", ""), json!({ "ok": null }));
}
