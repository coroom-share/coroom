use std::collections::HashSet;
use std::sync::Mutex;

use super::*;

mod announce;
mod axes;
mod choice;
mod keys;
mod unplug;

#[test]
fn hardware_scancodes_win_over_keycodes() {
    assert_eq!(evdev_from_android(29, 16), Some(16));
    assert_eq!(evdev_from_android(29, 0), Some(30));
    assert_eq!(evdev_from_android(29, -1), Some(30));
    assert_eq!(evdev_from_android(keycode::KEYCODE_BUTTON_A, 0x130), None);
    assert_eq!(evdev_from_android(keycode::KEYCODE_BUTTON_A, 0), None);
    assert_eq!(evdev_from_android(77, 0), None);
    assert_eq!(evdev_from_android(26, 0), None);
}

#[test]
fn the_keycode_table_has_no_repeats_and_only_keyboard_codes() {
    let keycodes: HashSet<i32> = KEYCODES.iter().map(|(k, _)| *k).collect();
    let codes: HashSet<u16> = KEYCODES.iter().map(|(_, c)| *c).collect();
    assert_eq!(keycodes.len(), KEYCODES.len(), "repeated KEYCODE_*");
    assert_eq!(codes.len(), KEYCODES.len(), "repeated evdev codes");
    for (keycode, code) in KEYCODES {
        assert!(
            *code > 0 && usize::from(*code) < evdev::KEY_LIMIT,
            "{keycode}"
        );
        assert!(pad_button(*keycode).is_none() || *keycode == keycode::KEYCODE_MENU);
    }
}

#[derive(Default)]
struct Link {
    events: Mutex<Vec<(InputEvent, Option<Instant>)>>,
    pads: Mutex<Vec<PadData>>,
    rumble: Mutex<Rumble>,
    unanswered: std::sync::atomic::AtomicBool,
    unplugged: Mutex<Vec<u8>>,
}

impl Link {
    fn take(&self) -> Vec<InputEvent> {
        std::mem::take(&mut *self.events.lock().unwrap())
            .into_iter()
            .map(|(event, _)| event)
            .collect()
    }

    fn take_pads(&self) -> Vec<PadData> {
        std::mem::take(&mut *self.pads.lock().unwrap())
    }
}

impl PadLink for Link {
    fn event(&self, event: InputEvent) {
        self.events.lock().unwrap().push((event, None));
    }
    fn event_at(&self, event: InputEvent, at: Instant) {
        self.events.lock().unwrap().push((event, Some(at)));
    }
    fn pad(&self, data: PadData) {
        self.pads.lock().unwrap().push(data);
    }
    fn raw(&self, _: u8) -> bool {
        false
    }
    fn answered(&self, _: u8) -> bool {
        !self.unanswered.load(std::sync::atomic::Ordering::Acquire)
    }
    fn outputs(&self) -> Vec<(u8, Vec<u8>)> {
        Vec::new()
    }
    fn rumble(&self, _: u8) -> Rumble {
        *self.rumble.lock().unwrap()
    }
    fn unplugged(&self, slot: u8) {
        self.unplugged.lock().unwrap().push(slot);
    }
}

#[derive(Clone, Default)]
struct AppMotors {
    set: Arc<Mutex<Vec<(i32, u8, Rumble)>>>,
    unsupported: bool,
}

impl AndroidMotors for AppMotors {
    fn set(&mut self, device_id: i32, slot: u8, rumble: Rumble) -> Result<(), String> {
        if self.unsupported {
            return Err("no vibrator".to_owned());
        }
        self.set.lock().unwrap().push((device_id, slot, rumble));
        Ok(())
    }
}

fn key(name: &str) -> PadKey {
    PadKey {
        vendor: 0x1234,
        product: 0x5678,
        name: name.to_owned(),
    }
}

fn pads() -> (AndroidPads, Arc<Link>, AppMotors) {
    let link = Arc::new(Link::default());
    let motors = AppMotors::default();
    let pads = AndroidPads::new(
        Arc::clone(&link) as Arc<dyn PadLink>,
        PadChoice::Auto,
        Box::new(motors.clone()),
    );
    (pads, link, motors)
}

fn connected() -> (AndroidPads, Arc<Link>, AppMotors) {
    let (mut pads, link, motors) = pads();
    pads.device_added(7, key("Sample gamepad"));
    pads.set_slot(Some(2));
    link.take();
    link.take_pads();
    (pads, link, motors)
}

fn pressed(slot: u8, button: GamepadButton, pressed: bool) -> InputEvent {
    InputEvent::GamepadButton {
        slot,
        button,
        pressed,
    }
}

fn axis(slot: u8, axis: GamepadAxis, value: i16) -> InputEvent {
    InputEvent::GamepadAxis { slot, axis, value }
}
