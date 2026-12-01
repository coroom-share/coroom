use super::*;

mod iso;

#[test]
fn keys_are_found_by_name() {
    assert_eq!(keycode_from_name("v"), Some(KeyCode::KeyV));
    assert_eq!(keycode_from_name("5"), Some(KeyCode::Digit5));
    assert_eq!(keycode_from_name("f12"), Some(KeyCode::F12));
    assert_eq!(keycode_from_name(" CapsLock "), Some(KeyCode::CapsLock));
    assert_eq!(keycode_from_name("Backquote"), Some(KeyCode::Backquote));
    assert_eq!(keycode_from_name("key"), None);
}
use std::collections::HashSet;

#[test]
fn the_table_has_no_repeated_codes() {
    let keys: HashSet<KeyCode> = KEYS.iter().map(|(key, _, _)| *key).collect();
    let evdevs: HashSet<u16> = KEYS.iter().map(|(_, evdev, _)| *evdev).collect();
    let scancodes: HashSet<u16> = KEYS.iter().map(|(_, _, sc)| *sc).collect();
    assert_eq!(keys.len(), KEYS.len(), "repeated winit keys");
    assert_eq!(evdevs.len(), KEYS.len(), "repeated evdev codes");
    assert_eq!(scancodes.len(), KEYS.len(), "repeated scancodes");
    for (key, evdev, scancode) in KEYS {
        assert!(
            *evdev > 0 && usize::from(*evdev) < evdev::KEY_LIMIT,
            "{key:?}"
        );
        assert!(
            matches!(scancode >> 8, 0x00 | 0xe0) && scancode & 0xff != 0,
            "{key:?}: {scancode:#06x}"
        );
    }
}

#[test]
fn evdev_and_scancodes_round_trip() {
    for (key, evdev, scancode) in KEYS {
        assert_eq!(evdev_from_keycode(*key), Some(*evdev));
        assert_eq!(keycode_from_evdev(*evdev), Some(*key));
        assert_eq!(scancode_from_evdev(*evdev), Some(Scancode(*scancode)));
        assert_eq!(evdev_from_scancode(Scancode(*scancode)), Some(*evdev));
        assert_eq!(
            evdev_from_physical(PhysicalKey::Code(*key)),
            Some(*evdev),
            "{key:?}"
        );
        assert_eq!(
            evdev_from_physical(PhysicalKey::Unidentified(NativeKeyCode::Windows(*scancode))),
            Some(*evdev)
        );
        assert_eq!(
            evdev_from_physical(PhysicalKey::Unidentified(NativeKeyCode::Xkb(
                u32::from(*evdev) + 8
            ))),
            Some(*evdev)
        );
    }
    assert_eq!(scancode_from_evdev(0), None);
    assert_eq!(scancode_from_evdev(999), None);
    assert_eq!(evdev_from_scancode(Scancode(0xe1_1d)), None);
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
#[test]
fn the_table_agrees_with_winit() {
    use winit::platform::scancode::PhysicalKeyExtScancode;
    let mut compared = 0;
    for (key, evdev, scancode) in KEYS {
        let Some(native) = key.to_scancode() else {
            continue;
        };
        let expected = if cfg!(target_os = "linux") {
            u32::from(*evdev)
        } else {
            u32::from(*scancode)
        };
        assert_eq!(native, expected, "{key:?}");
        compared += 1;
    }
    assert!(compared >= 100, "only {compared} keys compared");
}
