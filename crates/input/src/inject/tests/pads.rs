use super::*;

#[test]
fn pads_return_to_rest() {
    let mut pads = PadTracker::default();
    pads.note(
        ONE,
        &InputEvent::GamepadButton {
            slot: 2,
            button: GamepadButton::A,
            pressed: true,
        },
    );
    pads.note(
        ONE,
        &InputEvent::GamepadAxis {
            slot: 2,
            axis: GamepadAxis::LeftX,
            value: 1000,
        },
    );
    pads.note(
        TWO,
        &InputEvent::GamepadButton {
            slot: 3,
            button: GamepadButton::B,
            pressed: true,
        },
    );
    let neutral = pads.neutral_events(Some(ONE), None);
    assert_eq!(
        neutral,
        vec![
            InputEvent::GamepadButton {
                slot: 2,
                button: GamepadButton::A,
                pressed: false
            },
            InputEvent::GamepadAxis {
                slot: 2,
                axis: GamepadAxis::LeftX,
                value: 0
            }
        ]
    );
    assert!(pads.neutral_events(Some(ONE), None).is_empty());
    assert_eq!(pads.neutral_events(None, Some(3)).len(), 1);
}

#[test]
fn a_forgotten_slot_has_nothing_to_release() {
    let mut pads = PadTracker::default();
    let press = InputEvent::GamepadButton {
        slot: 1,
        button: GamepadButton::X,
        pressed: true,
    };
    pads.note(ONE, &press);
    pads.forget(1);
    assert!(pads.neutral_events(Some(ONE), None).is_empty());
    pads.note(ONE, &press);
    assert_eq!(pads.neutral_events(None, Some(1)).len(), 1);
}

#[test]
fn the_recording_sink_needs_an_assigned_slot() {
    let mut sink = RecordingSink::new();
    let pad = InputEvent::GamepadButton {
        slot: 2,
        button: GamepadButton::Y,
        pressed: true,
    };
    assert_eq!(sink.inject(&pad, ONE), Err(InputError::NoSuchSlot(2)));
    sink.assign_gamepad(2).unwrap();
    assert_eq!(sink.inject(&pad, ONE), Ok(()));
    assert_eq!(sink.assigned_slots(), vec![2]);
    sink.release_gamepad(2).unwrap();
    assert_eq!(sink.release_gamepad(2), Err(InputError::NoSuchSlot(2)));
    assert_eq!(sink.events_of(ONE), vec![pad]);
    assert_eq!(
        sink.log(),
        vec![
            Recorded::GamepadAssigned { slot: 2 },
            Recorded::Event {
                guest: ONE,
                event: pad
            },
            Recorded::GamepadReleased { slot: 2 },
        ]
    );
    assert!(sink.wait_for(Duration::from_millis(1), |log| log.len() == 3));
}

#[test]
fn gamepads_map_to_the_documented_keys() {
    let recording = RecordingSink::new();
    let mut sink = GamepadToKeys::new(recording.clone());
    sink.assign_gamepad(1).unwrap();
    let events = [
        InputEvent::GamepadButton {
            slot: 1,
            button: GamepadButton::A,
            pressed: true,
        },
        InputEvent::GamepadAxis {
            slot: 1,
            axis: GamepadAxis::LeftY,
            value: 30_000,
        },
        InputEvent::GamepadAxis {
            slot: 1,
            axis: GamepadAxis::LeftY,
            value: 31_000,
        },
        InputEvent::GamepadAxis {
            slot: 1,
            axis: GamepadAxis::LeftY,
            value: 0,
        },
        InputEvent::GamepadButton {
            slot: 1,
            button: GamepadButton::Guide,
            pressed: true,
        },
        InputEvent::MouseMove { dx: 3, dy: 4 },
    ];
    for event in &events {
        sink.inject(event, ONE).unwrap();
    }
    let expected = vec![
        InputEvent::Key {
            code: codes::KEY_SPACE,
            pressed: true,
        },
        InputEvent::Key {
            code: codes::KEY_W,
            pressed: true,
        },
        InputEvent::Key {
            code: codes::KEY_W,
            pressed: false,
        },
        InputEvent::MouseMove { dx: 3, dy: 4 },
    ];
    assert_eq!(recording.events_of(ONE), expected);

    let recording = RecordingSink::new();
    let mut sink = GamepadToKeys::new(recording.clone());
    sink.assign_gamepad(1).unwrap();
    let mut errors = Vec::new();
    assert_eq!(sink.inject_batch(&events, ONE, &mut errors), events.len());
    assert!(errors.is_empty());
    assert_eq!(recording.events_of(ONE), expected);
}
