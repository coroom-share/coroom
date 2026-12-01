use super::*;

#[test]
#[ignore = "needs access to /dev/uinput (coroom udev rule)"]
fn a_real_uinput_gamepad_tells_the_rumble_a_game_plays() {
    use crate::gamepad::{EvdevMotors, Motors};
    let mut device = create_gamepad(4).expect("uinput gamepad");
    let node = device
        .enumerate_dev_nodes_blocking()
        .expect("nodes")
        .filter_map(Result::ok)
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("event"))
        })
        .expect("node /dev/input/event*");
    let mut pad = VirtualPad::new(device);
    let (step, next) = mpsc::channel::<()>();
    let game = thread::spawn(move || {
        let mut motors = EvdevMotors::new(&node);
        motors.set(Rumble::new(0xC000, 0x2000)).expect("vibrate");
        next.recv().expect("step");
        motors.set(Rumble::OFF).expect("stop");
        next.recv().expect("step");
        drop(motors);
    });
    let wait_for = |pad: &mut VirtualPad, wanted: Rumble| {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if pad.service_ff(Instant::now()).expect("read") == Some(wanted) {
                return;
            }
            assert!(Instant::now() < deadline, "{wanted:?} did not arrive");
            thread::sleep(MS);
        }
    };
    wait_for(&mut pad, Rumble::new(0xC000, 0x2000));
    step.send(()).expect("step");
    wait_for(&mut pad, Rumble::OFF);
    step.send(()).expect("step");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !game.is_finished() {
        pad.service_ff(Instant::now()).expect("read");
        assert!(Instant::now() < deadline, "the erase did not finish");
        thread::sleep(MS);
    }
    game.join().expect("game thread");
    assert!(pad.rumble.effects.is_empty(), "erase");
}

#[test]
fn a_guest_pad_name_always_fits_uinput() {
    assert_eq!(uinput_name("Sample gamepad"), "Sample gamepad");
    let long = "\u{f1}".repeat(128);
    let name = uinput_name(&long);
    assert!(name.len() <= UINPUT_NAME_MAX && name.len() >= UINPUT_NAME_MAX - 1);
    assert!(long.starts_with(&name));
    assert_eq!(uinput_name("Sample\n\u{0}gamepad"), "Sample gamepad");
    assert_eq!(uinput_name(" \u{202e}\n"), "coroom Gamepad");
}

#[test]
#[ignore = "needs access to /dev/uinput (coroom udev rule)"]
fn a_real_uinput_gamepad_survives_the_longest_guest_name() {
    let identity = PadIdentity {
        name: "M".repeat(coroom_proto::input::MAX_PAD_NAME),
        vendor: 0x1234,
        product: 0x5678,
        version: 1,
    };
    let mut device = create_gamepad_as(&identity).expect("uinput gamepad");
    let name =
        std::fs::read_to_string(device.get_syspath().expect("sysfs").join("name")).expect("name");
    assert_eq!(name.trim_end(), "M".repeat(UINPUT_NAME_MAX));
}

#[test]
#[ignore = "needs access to /dev/uinput (coroom udev rule)"]
fn a_real_uinput_gamepad_looks_like_an_xbox_controller() {
    let mut device = create_gamepad(3).expect("uinput gamepad");
    let node = device
        .enumerate_dev_nodes_blocking()
        .expect("nodes")
        .filter_map(Result::ok)
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("event"))
        })
        .expect("node /dev/input/event*");
    let opened = evdev::Device::open(&node).expect("open the node");
    assert_eq!(opened.name(), Some("coroom Gamepad 3"));
    assert_eq!(opened.input_id().vendor(), GAMEPAD_VENDOR);
    assert_eq!(opened.input_id().product(), GAMEPAD_PRODUCT);
    let keys = opened.supported_keys().expect("buttons");
    assert!(keys.contains(KeyCode::BTN_SOUTH) && keys.contains(KeyCode::BTN_MODE));
    let axes = opened.supported_absolute_axes().expect("axes");
    assert!(axes.contains(AbsoluteAxisCode::ABS_RZ) && axes.contains(AbsoluteAxisCode::ABS_HAT0Y));
    let ff = opened.supported_ff().expect("rumble");
    assert!(ff.contains(FFEffectCode::FF_RUMBLE) && ff.contains(FFEffectCode::FF_GAIN));
    let mut pad = VirtualPad::new(device);
    pad.emit(&InputEvent::GamepadButton {
        slot: 3,
        button: GamepadButton::A,
        pressed: true,
    })
    .expect("emit");
}
