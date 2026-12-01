use std::sync::Arc;
use std::time::Instant;

use coroom_android::guest::{Devices, Emit, Guest, JoinRequest};
use coroom_android::mouse::{BUTTON_PRIMARY, BUTTON_SECONDARY};
use coroom_android::store::SealedStore;
use coroom_session::account::{AccountStorage, Credentials};
use coroom_session::codec::mediacodec::AndroidDecoderInfo;
use coroom_session::input::gamepad::PadKey;

const DPAD_UP: i32 = 19;

fn signed_in_store(dir: &std::path::Path) -> SealedStore {
    let store = SealedStore::new(dir, &[5u8; 32]).expect("store");
    store
        .save(&Credentials {
            server: "https://127.0.0.1:9".to_owned(),
            username: "ana".to_owned(),
            display_name: "Ana".to_owned(),
            user_id: 7,
            token: "change-me".to_owned(),
            expires_at: 0,
            trust_fingerprint: None,
            tcp_port: None,
        })
        .expect("save");
    store
}

fn devices() -> Arc<Devices> {
    let devices = Arc::new(Devices::default());
    let decoder: AndroidDecoderInfo = serde_json::from_value(serde_json::json!({
        "name": "c2.example.avc.decoder",
        "mime": "video/avc",
        "hardware": true,
        "low_latency": true,
        "max_width": 1920,
        "max_height": 1080,
        "max_fps": 60,
    }))
    .expect("decoder");
    devices.decoders.lock().expect("decoders").push(decoder);
    devices
}

#[test]
fn a_joined_guest_takes_mouse_gamepad_and_audio_settings_until_it_leaves() {
    let dir = tempfile::tempdir().expect("directory");
    let store = signed_in_store(dir.path());
    let devices = devices();
    let emit: Emit = Arc::new(|_| {});
    let request = JoinRequest {
        code: "K7Q2MZ".to_owned(),
        server: None,
        mic: false,
        mic_muted: true,
        game_volume: 50,
    };
    let guest = Guest::join(&store, &devices, &request, emit).expect("join");

    assert!(!guest.video_paused(), "each room starts with video on");
    assert!(guest.audio().mic_muted());
    assert!((guest.audio().game_gain() - 0.5).abs() < f32::EPSILON);

    guest.set_view(1280, 720);
    guest.mouse_move(3.5, -2.0);
    guest.mouse_wheel(0.0, 1.0);
    assert!(guest.mouse_button(BUTTON_PRIMARY, true));
    assert!(guest.mouse_button(BUTTON_SECONDARY, false));
    assert!(
        !guest.mouse_button(64, true),
        "a stylus button is no mouse button"
    );
    guest.mouse_release();

    let now = Instant::now();
    assert!(!guest.pad_key(5, DPAD_UP, true, now), "unknown gamepad");
    assert!(!guest.pad_motion(5, &[0.0; 4], now), "unknown gamepad");
    guest.pad_added(
        5,
        PadKey {
            vendor: 1,
            product: 2,
            name: "Example gamepad".to_owned(),
        },
    );
    assert!(guest.pad_key(5, DPAD_UP, true, now));
    assert!(guest.pad_motion(5, &[0.0; 4], now));
    guest.pad_removed(5);
    assert!(!guest.pad_key(5, DPAD_UP, false, now), "the gamepad left");

    guest.leave();
    assert!(guest.send_chat("hello").is_err(), "no longer in the room");
}
