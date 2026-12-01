use winit::keyboard::{KeyCode, NativeKeyCode, PhysicalKey};

use super::{Scancode, evdev};

#[cfg(test)]
mod tests;

mod table;
pub use table::KEYS;

const fn scancode_slot(scancode: u16) -> Option<usize> {
    let code = (scancode & 0xff) as usize;
    match scancode >> 8 {
        0x00 => Some(code),
        0xe0 => Some(256 + code),
        _ => None,
    }
}

const EVDEV_TO_SCANCODE: [u16; evdev::KEY_LIMIT] = {
    let mut table = [0u16; evdev::KEY_LIMIT];
    let mut i = 0;
    while i < KEYS.len() {
        table[KEYS[i].1 as usize] = KEYS[i].2;
        i += 1;
    }
    table
};

const SCANCODE_TO_EVDEV: [u16; 512] = {
    let mut table = [0u16; 512];
    let mut i = 0;
    while i < KEYS.len() {
        match scancode_slot(KEYS[i].2) {
            Some(slot) => table[slot] = KEYS[i].1,
            None => panic!("scancode with an unknown prefix in KEYS"),
        }
        i += 1;
    }
    table
};

pub fn evdev_from_keycode(code: KeyCode) -> Option<u16> {
    KEYS.iter()
        .find(|(key, _, _)| *key == code)
        .map(|(_, evdev, _)| *evdev)
}

pub fn keycode_from_evdev(code: u16) -> Option<KeyCode> {
    KEYS.iter()
        .find(|(_, evdev, _)| *evdev == code)
        .map(|(key, _, _)| *key)
}

pub fn keycode_from_name(name: &str) -> Option<KeyCode> {
    let name = name.trim();
    let mut chars = name.chars();
    let wanted = match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() => format!("Key{}", c.to_ascii_uppercase()),
        (Some(c), None) if c.is_ascii_digit() => format!("Digit{c}"),
        _ => name.to_owned(),
    };
    KEYS.iter()
        .map(|(key, _, _)| *key)
        .find(|key| format!("{key:?}").eq_ignore_ascii_case(&wanted))
}

pub fn evdev_from_physical(key: PhysicalKey) -> Option<u16> {
    match key {
        PhysicalKey::Code(code) => evdev_from_keycode(code),
        PhysicalKey::Unidentified(NativeKeyCode::Xkb(raw)) => u16::try_from(raw)
            .ok()
            .and_then(|raw| raw.checked_sub(8))
            .filter(|code| *code > 0 && usize::from(*code) < evdev::KEY_LIMIT),
        PhysicalKey::Unidentified(NativeKeyCode::Windows(scancode)) => {
            evdev_from_scancode(Scancode(scancode))
        }
        PhysicalKey::Unidentified(_) => None,
    }
}

pub fn scancode_from_evdev(code: u16) -> Option<Scancode> {
    EVDEV_TO_SCANCODE
        .get(usize::from(code))
        .copied()
        .filter(|scancode| *scancode != 0)
        .map(Scancode)
}

pub fn evdev_from_scancode(scancode: Scancode) -> Option<u16> {
    scancode_slot(scancode.0)
        .map(|slot| SCANCODE_TO_EVDEV[slot])
        .filter(|code| *code != 0)
}
