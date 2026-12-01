use super::*;
use crate::gamepad::tests::FakeMotors;

mod focus;
mod xinput;

#[test]
fn event_times_become_instants() {
    let now = Instant::now();
    let at = instant_of(SystemTime::now() - Duration::from_millis(20));
    let after = Instant::now();
    assert!(
        after.saturating_duration_since(at) >= Duration::from_millis(20),
        "{:?}",
        after.saturating_duration_since(at)
    );
    let age = now.saturating_duration_since(at);
    coroom_testkit::timing_assert!(
        age < Duration::from_millis(500),
        "a time from 20 ms ago comes out with {age:?}: the thread stalled"
    );
    assert!(instant_of(SystemTime::now() + Duration::from_secs(5)) <= Instant::now());
}

#[test]
fn pausing_rests_the_pad_and_resuming_sends_what_is_held() {
    let paused = pause_events(2, None);
    assert!(
        !paused
            .iter()
            .any(|event| matches!(event, InputEvent::GamepadDisconnected { .. })),
        "it does not disconnect"
    );
    for button in GamepadButton::ALL {
        assert!(paused.contains(&InputEvent::GamepadButton {
            slot: 2,
            button,
            pressed: false
        }));
    }
    for axis in GamepadAxis::ALL {
        assert!(paused.contains(&InputEvent::GamepadAxis {
            slot: 2,
            axis,
            value: 0
        }));
    }
    let resumed = pause_events(
        2,
        Some((vec![GamepadButton::A], vec![(GamepadAxis::LeftX, 12_000)])),
    );
    let pressed: Vec<_> = resumed
        .iter()
        .filter(|event| matches!(event, InputEvent::GamepadButton { .. }))
        .collect();
    assert_eq!(
        pressed,
        [&InputEvent::GamepadButton {
            slot: 2,
            button: GamepadButton::A,
            pressed: true
        }]
    );
    assert!(resumed.contains(&InputEvent::GamepadAxis {
        slot: 2,
        axis: GamepadAxis::LeftX,
        value: 12_000
    }));
    assert!(resumed.contains(&InputEvent::GamepadAxis {
        slot: 2,
        axis: GamepadAxis::RightY,
        value: 0
    }));
}

#[test]
fn the_extra_linux_mapping_is_valid() {
    let mapping = MAPPINGS
        .lines()
        .find(|line| line.starts_with("03000000c82d00001260000011010000,"))
        .unwrap();
    assert!(mapping.starts_with("03000000c82d00001260000011010000,"));
    assert!(
        mapping.contains("rightx:a2,righty:a3"),
        "right stick on ABS_Z/ABS_RZ"
    );
    assert!(
        mapping.contains("lefttrigger:a5,righttrigger:a4"),
        "triggers on BRAKE/GAS"
    );
    assert!(mapping.ends_with("platform:Linux,"));
}

struct FakeLink {
    raw: AtomicBool,
    rumble: Rumble,
}

impl PadLink for FakeLink {
    fn event(&self, _: InputEvent) {}
    fn pad(&self, _: PadData) {}
    fn raw(&self, _: u8) -> bool {
        self.raw.load(Ordering::Acquire)
    }
    fn answered(&self, _: u8) -> bool {
        true
    }
    fn outputs(&self) -> Vec<(u8, Vec<u8>)> {
        Vec::new()
    }
    fn rumble(&self, _: u8) -> Rumble {
        self.rumble
    }
}

fn raw_pad(hid: bool) -> RawPad {
    RawPad {
        stop: Arc::new(AtomicBool::new(false)),
        thread: None,
        outputs: None,
        hid,
        declared: Arc::new(Mutex::new(None)),
        dead: Arc::new(AtomicBool::new(false)),
        xinput: None,
    }
}

#[test]
fn a_passthrough_pad_never_gets_the_converted_rumble() {
    let link = FakeLink {
        raw: AtomicBool::new(false),
        rumble: Rumble::new(0xFFFF, 0x8000),
    };
    assert_eq!(slot_rumble(&link, 1, None), link.rumble);
    assert_eq!(slot_rumble(&link, 1, Some(&raw_pad(false))), link.rumble);
    let hid = raw_pad(true);
    assert_eq!(slot_rumble(&link, 1, Some(&hid)), link.rumble);

    let mut motors = FakeMotors::default();
    let mut rumble = PadRumble::new("Test gamepad", "nothing to check");
    rumble.deliver(&mut motors, slot_rumble(&link, 1, Some(&hid)));
    link.raw.store(true, Ordering::Release);
    for _ in 0..3 {
        rumble.deliver(&mut motors, slot_rumble(&link, 1, Some(&hid)));
    }
    assert_eq!(motors.set, vec![link.rumble, Rumble::OFF]);
    let mut fresh = FakeMotors::default();
    let mut other = PadRumble::new("Another gamepad", "nothing to check");
    for _ in 0..3 {
        other.deliver(&mut fresh, slot_rumble(&link, 2, Some(&hid)));
    }
    assert!(fresh.set.is_empty(), "{:?}", fresh.set);
}

#[cfg(target_os = "linux")]
#[test]
fn gilrs_never_drives_the_motors_on_linux() {
    const { assert!(!GILRS_FORCE_FEEDBACK) };
    let _builder = gilrs_builder();
}

#[test]
fn the_xbox_vocabulary_is_mapped() {
    assert_eq!(button(Button::West), Some(GamepadButton::X));
    assert_eq!(button(Button::LeftTrigger), Some(GamepadButton::LeftBumper));
    assert_eq!(button(Button::LeftTrigger2), None, "LT goes as an axis");
    assert_eq!(axis(Axis::LeftStickY), Some(GamepadAxis::LeftY));
    assert_eq!(axis(Axis::DPadX), None);
}

#[test]
fn controllers_are_listed_without_a_session() {
    let link = crate::gamepad::NoLink;
    assert!(!link.raw(1) && link.answered(1));
    assert!(link.outputs().is_empty());
    assert_eq!(link.rumble(1), Rumble::OFF);
    let capture = GamepadCapture::spawn(Arc::new(link), PadChoice::Auto).expect("thread");
    capture.rescan();
    assert!(
        capture
            .seen()
            .iter()
            .all(|pad| pad.state != SeenState::Active)
    );
    assert!(capture.pads().iter().all(|pad| !pad.active));
}
