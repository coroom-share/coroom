use std::sync::Arc;

use coroom_android::app::App;
use coroom_android::store::SealedStore;
use coroom_session::input::gamepad::PadKey;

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
