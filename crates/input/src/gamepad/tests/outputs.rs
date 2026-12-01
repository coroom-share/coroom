use super::*;

#[test]
fn host_outputs_reach_the_pad_of_their_slot_with_their_size() {
    let (mut outputs, written) = outputs_with(false);
    outputs.deliver(
        2,
        vec![
            (2, vec![0x05, 0xFF, 0x04, 0x00, 0x80, 0x40]),
            (3, vec![0x05, 0xFF, 0x04]),
            (2, vec![]),
            (2, {
                let mut data = vec![0x05, 0xFF, 0x04, 0x00, 0x00, 0x00];
                data.resize(64, 0);
                data
            }),
        ],
    );
    let written = written.lock().unwrap();
    assert_eq!(written.len(), 2);
    assert!(written.iter().all(|data| data.len() == 32));
    assert_eq!(&written[0][..6], &[0x05, 0xFF, 0x04, 0x00, 0x80, 0x40]);
    assert!(written[0][6..].iter().all(|b| *b == 0));
    assert_eq!(&written[1][..6], &[0x05, 0xFF, 0x04, 0x00, 0x00, 0x00]);
    assert_eq!(outputs.counts(), (2, 0));
    assert!(!outputs.warned());
}

#[test]
fn a_pad_that_refuses_outputs_is_warned_about_once() {
    let (mut outputs, written) = outputs_with(true);
    outputs.deliver(1, vec![(1, vec![0x05, 0xFF]), (1, vec![0x05, 0x00])]);
    outputs.deliver(1, vec![(1, vec![0x05, 0x10])]);
    assert!(written.lock().unwrap().is_empty());
    assert_eq!(outputs.counts(), (0, 3));
    assert!(outputs.warned(), "it warns (once) that they do not arrive");
}

#[test]
fn host_rumble_reaches_the_motors_once_per_change_and_stops() {
    let mut motors = FakeMotors::default();
    let mut rumble = PadRumble::new("Test gamepad", "nothing to check");
    rumble.deliver(&mut motors, Rumble::OFF);
    assert!(motors.set.is_empty());
    let strong = Rumble::new(0xFFFF, 0);
    rumble.deliver(&mut motors, strong);
    rumble.deliver(&mut motors, strong);
    rumble.deliver(&mut motors, Rumble::new(0x8000, 0x4000));
    assert_eq!(rumble.current(), Rumble::new(0x8000, 0x4000));
    rumble.stop(&mut motors);
    rumble.stop(&mut motors);
    assert_eq!(
        motors.set,
        vec![strong, Rumble::new(0x8000, 0x4000), Rumble::OFF]
    );
    assert_eq!(rumble.counts(), (3, 0));
    assert!(!rumble.warned());
}

#[cfg(target_os = "linux")]
#[test]
fn the_evdev_node_opens_only_with_the_first_rumble() {
    let missing = std::env::temp_dir().join("coroom-missing").join("event99");
    let mut motors = EvdevMotors::new(&missing);
    assert_eq!(motors.set(Rumble::OFF), Ok(()));
    let err = motors.set(Rumble::new(1, 1)).expect_err("no node");
    assert!(err.contains("cannot open"), "{err}");
    let dir = std::env::temp_dir().join(format!("coroom-motors-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("directory");
    let file = dir.join("event0");
    std::fs::write(&file, b"").expect("file");
    motors.follow(&file);
    assert_eq!(motors.node(), file);
    assert!(motors.set(Rumble::new(1, 1)).is_err());
    assert_eq!(std::fs::read(&file).expect("read"), b"");
    std::fs::remove_dir_all(&dir).expect("clean up");
}

#[test]
fn a_pad_without_rumble_is_warned_about_once() {
    let mut motors = FakeMotors {
        unsupported: true,
        ..FakeMotors::default()
    };
    let mut rumble = PadRumble::new("Gamepad without motors", "nothing to check");
    rumble.deliver(&mut motors, Rumble::new(0xFFFF, 0xFFFF));
    rumble.deliver(&mut motors, Rumble::new(0x1000, 0));
    assert!(rumble.warned(), "it warns (once) that it does not vibrate");
    assert_eq!(rumble.counts(), (0, 2));
    assert_eq!(rumble.current(), Rumble::OFF);
    rumble.stop(&mut motors);
    assert_eq!(rumble.counts(), (0, 2));
}
