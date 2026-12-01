use super::*;

#[test]
fn a_batch_with_a_missing_device_writes_nothing() {
    let events = [
        InputEvent::Key {
            code: codes::KEY_A,
            pressed: true,
        },
        InputEvent::MouseMove { dx: 1, dy: 0 },
        InputEvent::Key {
            code: codes::KEY_A,
            pressed: false,
        },
    ];
    let mut written = Vec::new();
    let failing = all_or_nothing(
        &events,
        |event| match event {
            InputEvent::Key { .. } => Ok(Some("keyboard")),
            _ => Err(InputError::NotReady("no pointer".into())),
        },
        |device, event| written.push((device, *event)),
    );
    assert_eq!(failing, Err(InputError::NotReady("no pointer".into())));
    assert!(written.is_empty(), "nothing was half written: {written:?}");

    let touched = all_or_nothing(
        &events,
        |event| match event {
            InputEvent::Key { .. } => Ok(Some("keyboard")),
            InputEvent::MouseMove { .. } => Ok(Some("pointer")),
            _ => Ok(None),
        },
        |device, event| written.push((device, *event)),
    );
    assert_eq!(touched, Ok(vec!["keyboard", "pointer"]), "without repeats");
    assert_eq!(written.len(), 3);
    assert_eq!(written[2], ("keyboard", events[2]));

    let touched = all_or_nothing(
        &[InputEvent::ReleaseAll],
        |_| Ok(None::<&str>),
        |_, _| unreachable!(),
    );
    assert_eq!(touched, Ok(Vec::new()));
}

#[test]
fn axes_follow_the_xpad_layout() {
    assert_eq!(
        axis_value(GamepadAxis::LeftY, 32767),
        (AbsoluteAxisCode::ABS_Y, -32767),
        "up on the wire is negative in evdev"
    );
    assert_eq!(
        axis_value(GamepadAxis::LeftY, i16::MIN),
        (AbsoluteAxisCode::ABS_Y, 32767)
    );
    assert_eq!(
        axis_value(GamepadAxis::RightTrigger, i16::MAX),
        (AbsoluteAxisCode::ABS_RZ, 255)
    );
    assert_eq!(
        axis_value(GamepadAxis::LeftTrigger, -5),
        (AbsoluteAxisCode::ABS_Z, 0)
    );
    assert_eq!(button_code(GamepadButton::X), Some(KeyCode::BTN_NORTH));
    assert_eq!(button_code(GamepadButton::DPadUp), None);
}

#[test]
fn the_sink_is_lazy() {
    let mut sink = LinuxSink::new(Some(Box::new(|| Err("no portal in the test".into()))));
    assert_eq!(
        sink.inject(
            &InputEvent::GamepadButton {
                slot: 1,
                button: GamepadButton::A,
                pressed: true
            },
            GuestId(1)
        ),
        Err(InputError::NoSuchSlot(1))
    );
    assert_eq!(sink.release_all(GuestId(1)), Ok(()));
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        match sink.inject(
            &InputEvent::Key {
                code: 30,
                pressed: true,
            },
            GuestId(1),
        ) {
            Err(InputError::NotReady(_)) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            other => {
                assert_eq!(
                    other,
                    Err(InputError::Unsupported("no portal in the test".into()))
                );
                break;
            }
        }
    }
}
