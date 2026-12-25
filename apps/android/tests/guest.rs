use std::sync::{Arc, Mutex};
use std::time::Instant;

use coroom_android::events::{OutgoingImage, UiEvent};
use coroom_android::guest::{Devices, Emit, Guest, JoinRequest};
use coroom_android::mouse::{BUTTON_PRIMARY, BUTTON_SECONDARY};
use coroom_session::codec::mediacodec::AndroidDecoderInfo;
use coroom_session::codec::picture::{Format, Picture, Preview};
use coroom_session::input::gamepad::PadKey;

use common::signed_in_store;

mod common;

const DPAD_UP: i32 = 19;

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

fn joined(dir: &std::path::Path, emit: Emit) -> Arc<Guest> {
    let store = signed_in_store(dir);
    let request = JoinRequest {
        code: "K7Q2MZ".to_owned(),
        server: None,
        mic: false,
        mic_muted: true,
        game_volume: 50,
    };
    Guest::join(&store, &devices(), &request, emit).expect("join")
}

#[test]
fn a_joined_guest_takes_mouse_gamepad_and_audio_settings_until_it_leaves() {
    let dir = tempfile::tempdir().expect("directory");
    let guest = joined(dir.path(), Arc::new(|_| {}));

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

fn picture() -> Picture {
    Picture {
        format: Format::Png,
        width: 2,
        height: 1,
        bytes: vec![1, 2, 3],
        preview: Preview {
            width: 1,
            height: 1,
            rgb: vec![0; 3],
        },
    }
}

#[test]
fn images_wait_in_the_tray_and_a_refused_one_keeps_its_text() {
    let dir = tempfile::tempdir().expect("directory");
    let shown: Arc<Mutex<Vec<Vec<OutgoingImage>>>> = Arc::default();
    let queue = Arc::clone(&shown);
    let guest = joined(
        dir.path(),
        Arc::new(move |event| {
            if let UiEvent::ChatOutbox { images } = event {
                queue.lock().expect("queue").push(images);
            }
        }),
    );
    let last = || shown.lock().expect("queue").last().cloned().expect("event");
    let only = || {
        let [image] = <[OutgoingImage; 1]>::try_from(last()).expect("one image");
        image
    };
    assert!(last().is_empty(), "a new room starts without images");
    guest.send_chat("  ").expect("nothing to send");

    guest.add_image(1, picture()).expect("room in the tray");
    let waiting = only();
    assert_eq!(waiting.image.progress.state, "tray");
    assert_eq!(
        guest.image_bytes(&waiting.image.id).as_deref(),
        Some(&vec![1, 2, 3])
    );
    assert!(guest.send_chat(&"a".repeat(5000)).is_err(), "too long");
    assert_eq!(only().image.progress.state, "tray", "the image waits");

    guest.send_chat("hello").expect("the image says why");
    let refused = only();
    assert_eq!(refused.image.progress.state, "failed", "there is no host");
    assert_eq!(refused.text, "hello");
    assert!(refused.error.is_some());
    guest.retry_image(refused.key);
    assert_eq!(only().text, "hello");
    guest.fetch_image("not an id");
    assert_eq!(guest.image_bytes(&"0".repeat(32)), None);
    guest.remove_image(refused.key);
    assert!(last().is_empty());

    guest.leave();
    let events = shown.lock().expect("queue").len();
    assert!(
        guest.add_image(1, picture()).is_err(),
        "nobody would see it"
    );
    assert!(guest.send_chat("hello").is_err(), "no longer in the room");
    assert_eq!(shown.lock().expect("queue").len(), events);
}
