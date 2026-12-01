use super::*;

#[test]
fn the_choice_picks_the_pad_and_follows_hotplug() {
    let (mut pads, link, _) = pads();
    pads.set_slot(Some(1));
    pads.device_added(10, key("First"));
    assert_eq!(pads.active(), Some((1, 10)));
    pads.device_added(11, key("Second"));
    assert_eq!(pads.active(), Some((1, 11)));
    assert_eq!(
        link.take(),
        vec![
            InputEvent::GamepadConnected {
                slot: 1,
                kind: GamepadKind::Xbox
            },
            InputEvent::GamepadDisconnected { slot: 1 },
            InputEvent::GamepadConnected {
                slot: 1,
                kind: GamepadKind::Xbox
            },
        ]
    );
    let at = Instant::now();
    assert!(pads.on_key(10, keycode::KEYCODE_BUTTON_A, true, at));
    assert!(pads.on_motion(
        10,
        &PadAxes {
            x: 1.0,
            ..PadAxes::default()
        },
        at
    ));
    assert!(link.take().is_empty());
    pads.set_choice(PadChoice::Pad(key("First")));
    assert_eq!(pads.active(), Some((1, 10)));
    assert_eq!(link.take().len(), 2);
    pads.device_removed(10);
    assert_eq!(pads.active(), None);
    assert_eq!(
        link.take(),
        vec![InputEvent::GamepadDisconnected { slot: 1 }]
    );
    pads.device_removed(10);
    assert!(link.take().is_empty());
    pads.device_added(12, key("First"));
    assert_eq!(pads.active(), Some((1, 12)));
    pads.set_choice(PadChoice::Auto);
    assert_eq!(pads.active(), Some((1, 12)));
    pads.device_removed(12);
    assert_eq!(pads.active(), Some((1, 11)));
    link.take();
    pads.on_motion(
        11,
        &PadAxes {
            x: 1.0,
            ..PadAxes::default()
        },
        at,
    );
    assert_eq!(link.take(), vec![axis(1, GamepadAxis::LeftX, i16::MAX)]);
}

#[test]
fn host_rumble_reaches_the_app_motors_and_stops() {
    let (mut pads, link, motors) = connected();
    pads.poll();
    assert!(motors.set.lock().unwrap().is_empty());
    *link.rumble.lock().unwrap() = Rumble::new(0xFFFF, 0x8000);
    pads.poll();
    pads.poll();
    *link.rumble.lock().unwrap() = Rumble::new(0x1000, 0);
    pads.poll();
    pads.set_slot(None);
    pads.poll();
    assert_eq!(
        *motors.set.lock().unwrap(),
        vec![
            (7, 2, Rumble::new(0xFFFF, 0x8000)),
            (7, 2, Rumble::new(0x1000, 0)),
            (7, 2, Rumble::OFF),
        ]
    );
    motors.set.lock().unwrap().clear();
    pads.set_slot(Some(4));
    pads.poll();
    drop(pads);
    assert_eq!(
        *motors.set.lock().unwrap(),
        vec![(7, 4, Rumble::new(0x1000, 0)), (7, 4, Rumble::OFF)]
    );
}

#[test]
fn a_pad_without_a_vibrator_is_tried_and_left_alone() {
    let link = Arc::new(Link::default());
    let motors = AppMotors {
        unsupported: true,
        ..AppMotors::default()
    };
    let mut pads = AndroidPads::new(
        Arc::clone(&link) as Arc<dyn PadLink>,
        PadChoice::Auto,
        Box::new(motors.clone()),
    );
    pads.device_added(7, key("Gamepad without motors"));
    pads.set_slot(Some(1));
    *link.rumble.lock().unwrap() = Rumble::new(0xFFFF, 0xFFFF);
    pads.poll();
    pads.poll();
    pads.set_slot(None);
    assert!(motors.set.lock().unwrap().is_empty());
}
