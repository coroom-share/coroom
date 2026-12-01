use super::super::*;

fn pressed(events: &[InputEvent]) -> Vec<(GamepadButton, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            InputEvent::GamepadButton {
                button, pressed, ..
            } => Some((*button, *pressed)),
            _ => None,
        })
        .collect()
}

fn moved(events: &[InputEvent]) -> Vec<(GamepadAxis, i16)> {
    events
        .iter()
        .filter_map(|event| match event {
            InputEvent::GamepadAxis { axis, value, .. } => Some((*axis, *value)),
            _ => None,
        })
        .collect()
}

#[test]
fn each_xinput_button_bit_is_its_own_button() {
    let mut seen: Vec<GamepadButton> = X_BUTTONS.iter().map(|(_, button)| *button).collect();
    seen.sort_by_key(|button| format!("{button:?}"));
    seen.dedup();
    assert_eq!(seen.len(), GamepadButton::ALL.len(), "every button once");
    let bits = X_BUTTONS.iter().fold(0u16, |all, (bit, _)| {
        assert_eq!(all & bit, 0, "{bit:#06x} twice");
        all | bit
    });
    assert_eq!(bits, 0xF7FF, "every XInput button bit, 0x0800 is unused");
}

#[test]
fn a_reading_becomes_only_what_changed() {
    let rest = XReading::default();
    assert!(x_changes(2, &rest, &rest).is_empty());
    let a = XReading {
        buttons: 0x1000 | 0x0001,
        ..rest
    };
    let events = x_changes(2, &rest, &a);
    assert_eq!(
        pressed(&events),
        [(GamepadButton::DPadUp, true), (GamepadButton::A, true)]
    );
    assert!(
        events
            .iter()
            .all(|event| matches!(event, InputEvent::GamepadButton { slot: 2, .. }))
    );
    let b = XReading {
        buttons: 0x1000,
        ..rest
    };
    assert_eq!(
        pressed(&x_changes(2, &a, &b)),
        [(GamepadButton::DPadUp, false)]
    );
    let stick = XReading {
        thumbs: [i16::MAX, i16::MIN, 300, 0],
        right_trigger: u8::MAX,
        ..b
    };
    assert_eq!(
        moved(&x_changes(2, &b, &stick)),
        [
            (GamepadAxis::LeftX, i16::MAX),
            (GamepadAxis::LeftY, -i16::MAX),
            (GamepadAxis::RightTrigger, i16::MAX),
        ],
        "up is positive as in the system API; a tiny push stays in the dead zone"
    );
    assert!(pressed(&x_changes(2, &b, &stick)).is_empty());
}

#[test]
fn the_xinput_user_is_the_only_one_or_the_one_that_moved_with_the_system_pad() {
    let none = [false; X_USERS];
    assert_eq!(x_user(none, none, true, None), None);
    let one = [false, true, false, false];
    assert_eq!(x_user(one, none, false, None), Some(1));
    let two = [true, true, false, false];
    assert_eq!(
        x_user(two, none, false, None),
        None,
        "which one is not known yet"
    );
    assert_eq!(
        x_user(two, [false, true, false, false], false, None),
        None,
        "a move without the system pad moving tells nothing"
    );
    assert_eq!(
        x_user(two, [false, true, false, false], true, None),
        Some(1)
    );
    assert_eq!(x_user(two, [true, true, false, false], true, None), None);
    assert_eq!(x_user(two, none, false, Some(0)), Some(0), "it stays");
    assert_eq!(
        x_user(one, none, false, Some(0)),
        Some(1),
        "gone, the only one left"
    );
}

#[test]
fn a_reading_pad_does_not_rest_without_focus() {
    let shared = XShared::default();
    assert!(!shared.reading());
    shared.reading.store(true, Ordering::Release);
    assert!(shared.reading());
    assert!(!rests(false, false, NEEDS_FOCUS, !shared.reading()));
}
