use super::*;

#[cfg(not(target_os = "android"))]
#[test]
fn the_keycode_table_agrees_with_the_desktop_one() {
    use crate::keymap::keycode_from_evdev;
    let name = |keycode: i32| {
        evdev_from_android(keycode, 0)
            .and_then(keycode_from_evdev)
            .map(|key| format!("{key:?}"))
            .unwrap_or_else(|| format!("no key ({keycode})"))
    };
    for (index, letter) in ('A'..='Z').enumerate() {
        assert_eq!(name(29 + index as i32), format!("Key{letter}"));
    }
    for digit in 0..10 {
        assert_eq!(name(7 + digit), format!("Digit{digit}"));
        assert_eq!(name(144 + digit), format!("Numpad{digit}"));
    }
    for f in 1..=12 {
        assert_eq!(name(130 + f), format!("F{f}"));
    }
    let named = [
        (55, "Comma"),
        (56, "Period"),
        (57, "AltLeft"),
        (58, "AltRight"),
        (59, "ShiftLeft"),
        (60, "ShiftRight"),
        (61, "Tab"),
        (62, "Space"),
        (66, "Enter"),
        (67, "Backspace"),
        (68, "Backquote"),
        (69, "Minus"),
        (70, "Equal"),
        (71, "BracketLeft"),
        (72, "BracketRight"),
        (73, "Backslash"),
        (74, "Semicolon"),
        (75, "Quote"),
        (76, "Slash"),
        (82, "ContextMenu"),
        (92, "PageUp"),
        (93, "PageDown"),
        (19, "ArrowUp"),
        (20, "ArrowDown"),
        (21, "ArrowLeft"),
        (22, "ArrowRight"),
        (111, "Escape"),
        (112, "Delete"),
        (113, "ControlLeft"),
        (114, "ControlRight"),
        (115, "CapsLock"),
        (116, "ScrollLock"),
        (117, "SuperLeft"),
        (118, "SuperRight"),
        (120, "PrintScreen"),
        (121, "Pause"),
        (122, "Home"),
        (123, "End"),
        (124, "Insert"),
        (143, "NumLock"),
        (154, "NumpadDivide"),
        (155, "NumpadMultiply"),
        (156, "NumpadSubtract"),
        (157, "NumpadAdd"),
        (158, "NumpadDecimal"),
        (159, "NumpadComma"),
        (160, "NumpadEnter"),
        (161, "NumpadEqual"),
        (24, "AudioVolumeUp"),
        (25, "AudioVolumeDown"),
        (164, "AudioVolumeMute"),
        (85, "MediaPlayPause"),
        (86, "MediaStop"),
        (87, "MediaTrackNext"),
        (88, "MediaTrackPrevious"),
        (65, "LaunchMail"),
        (84, "BrowserSearch"),
        (125, "BrowserForward"),
        (174, "BrowserFavorites"),
        (210, "LaunchApp2"),
        (223, "Sleep"),
        (224, "WakeUp"),
        (285, "BrowserRefresh"),
        (213, "NonConvert"),
        (214, "Convert"),
        (215, "KanaMode"),
        (216, "IntlYen"),
        (217, "IntlRo"),
    ];
    for (keycode, expected) in named {
        assert_eq!(name(keycode), expected, "KEYCODE {keycode}");
    }
    let mut extra: Vec<u16> = KEYCODES
        .iter()
        .map(|(_, code)| *code)
        .filter(|code| keycode_from_evdev(*code).is_none())
        .collect();
    extra.sort_unstable();
    assert_eq!(
        extra,
        vec![
            85, 133, 135, 137, 138, 150, 161, 167, 168, 179, 180, 200, 201, 208, 224, 225
        ]
    );
}

#[test]
fn pad_buttons_use_the_xbox_vocabulary() {
    use keycode::*;
    assert_eq!(pad_button(KEYCODE_BUTTON_A), Some(GamepadButton::A));
    assert_eq!(pad_button(KEYCODE_BUTTON_Y), Some(GamepadButton::Y));
    assert_eq!(
        pad_button(KEYCODE_BUTTON_L1),
        Some(GamepadButton::LeftBumper)
    );
    assert_eq!(pad_button(KEYCODE_BUTTON_SELECT), Some(GamepadButton::Back));
    assert_eq!(pad_button(KEYCODE_BACK), Some(GamepadButton::Back));
    assert_eq!(pad_button(KEYCODE_MENU), Some(GamepadButton::Start));
    assert_eq!(pad_button(KEYCODE_BUTTON_MODE), Some(GamepadButton::Guide));
    assert_eq!(
        pad_button(KEYCODE_BUTTON_THUMBR),
        Some(GamepadButton::RightStick)
    );
    assert_eq!(pad_button(KEYCODE_BUTTON_L2), None);
    assert_eq!(pad_button(KEYCODE_DPAD_UP), None);
}

#[test]
fn axes_are_read_by_their_android_number() {
    let axes = PadAxes::from_values(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0]);
    assert_eq!(
        axes,
        PadAxes {
            x: 0.1,
            y: 0.2,
            z: 0.3,
            rz: 0.4,
            ltrigger: 0.5,
            rtrigger: 0.6,
            brake: 0.7,
            gas: 0.8,
            hat_x: 0.9,
            hat_y: 1.0,
        }
    );
    let mut short = PadAxes::from_values(&[1.0]);
    assert_eq!(short.x, 1.0);
    assert_eq!(short.y, 0.0);
    short.set(12, 1.0);
    short.set(axis::AXIS_BRAKE, 0.25);
    assert_eq!(short.brake, 0.25);
}

#[test]
fn event_times_become_instants() {
    let at = event_instant(1_000, 1_020);
    let age = Instant::now().saturating_duration_since(at);
    assert!(age >= Duration::from_millis(20), "{age:?}");
    coroom_testkit::timing_assert!(
        age < Duration::from_millis(500),
        "an event from 20 ms ago comes out with {age:?}: the thread stalled"
    );
    assert!(event_instant(2_000, 1_000) <= Instant::now());
}
