use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_android::app::App;
use coroom_android::store::SealedStore;
use coroom_session::input::gamepad::PadKey;

mod common;

const DECODERS: &str = r#"{"decoders": [{"name": "c2.example.avc.decoder", "mime": "video/avc",
    "hardware": true, "max_width": 1920, "max_height": 1080, "max_fps": 60}]}"#;

fn app(dir: &std::path::Path) -> Arc<App> {
    let store = SealedStore::new(dir, &[3u8; 32]).expect("store");
    assert_eq!(store.dir(), dir);
    Arc::new(App::new(store, "Test phone".to_owned()))
}

#[test]
fn the_store_keeps_the_directory_it_was_given() {
    let dir = tempfile::tempdir().expect("directory");
    let store = SealedStore::new(dir.path().join("files"), &[3u8; 32]).expect("store");
    assert_eq!(store.dir(), dir.path().join("files"));
}

#[test]
fn hot_plugged_gamepads_are_kept_in_the_devices_without_a_room() {
    let dir = tempfile::tempdir().expect("directory");
    let app = app(dir.path());
    let key = PadKey {
        vendor: 1,
        product: 2,
        name: "Example gamepad".to_owned(),
    };
    app.pad_added(4, key.clone());
    app.pad_added(9, key.clone());
    let pads = app.devices().pads.lock().expect("pads").clone();
    assert_eq!(pads, vec![(4, key.clone()), (9, key)]);
    app.pad_removed(4);
    assert_eq!(app.devices().pads.lock().expect("pads").len(), 1);
}

#[test]
fn stopping_a_waiting_room_that_is_not_open_does_nothing() {
    let dir = tempfile::tempdir().expect("directory");
    let app = app(dir.path());
    app.stop_lobby();
    app.stop_lobby();
    assert!(app.guest().is_none());
}

#[test]
fn joining_another_room_is_not_the_end_of_the_first_one() {
    let dir = tempfile::tempdir().expect("directory");
    let store = common::signed_in_store(dir.path());
    let app = Arc::new(App::new(store, "Test phone".to_owned()));
    app.call("set_decoders", DECODERS);
    let mut events = Vec::new();
    for code in ["K7Q2MZ", "M4P9XB"] {
        let muted = code == "M4P9XB";
        app.call(
            "join",
            &format!(r#"{{"code": "{code}", "muted": {muted}}}"#),
        );
        let mut wait_for = |what: &str, limit: Duration| {
            let deadline = Instant::now() + limit;
            while Instant::now() < deadline {
                if let Some(event) = app.next_event(Duration::from_millis(50)) {
                    let found = event.contains(what);
                    events.push(event);
                    if found {
                        return true;
                    }
                }
            }
            false
        };
        assert!(wait_for("join_progress", Duration::from_secs(10)), "{code}");
        wait_for("ended", Duration::from_millis(500));
        let guest = app.guest().expect("in the room");
        assert_eq!(guest.audio().mic_muted(), muted, "{code}");
    }
    let ended: Vec<_> = events
        .iter()
        .filter(|event| event.contains("ended"))
        .collect();
    assert!(ended.is_empty(), "{ended:?}");
    app.leave();
}

#[test]
fn leaving_while_a_room_is_joined_leaves_it() {
    let dir = tempfile::tempdir().expect("directory");
    let store = common::signed_in_store(dir.path());
    let app = Arc::new(App::new(store, "Test phone".to_owned()));
    app.call("set_decoders", DECODERS);
    for pause in [0, 10, 40] {
        app.call("join", r#"{"code": "K7Q2MZ", "muted": false}"#);
        std::thread::sleep(Duration::from_millis(pause));
        app.leave();
        let deadline = Instant::now() + Duration::from_millis(700);
        while Instant::now() < deadline {
            assert!(app.guest().is_none(), "inside with no screen");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
