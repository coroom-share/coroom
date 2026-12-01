use std::time::{Duration, Instant};

use coroom_proto::hid::HidSummary;
use coroom_proto::input::PadData;
pub use coroom_proto::input::PadNote;
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

use crate::{GamepadAxis, InputError, InputEvent, Rumble};

#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(not(target_os = "android"))]
pub use desktop::{
    GILRS_FORCE_FEEDBACK, GamepadCapture, GilrsMotors, MAPPINGS, RESEND, axis, button,
};

#[cfg(test)]
mod tests;

mod choice;
pub mod dualsense;
mod filter;
mod outputs;
mod readable;
mod rumble;
mod seen;
pub(crate) use choice::pick_index;
pub use choice::{is_xinput_path, pick_or_ask, report};
pub use filter::{AxisFilter, stick_value, trigger_value};
pub use outputs::{OutputWriter, PadOutputs, usb_name};
pub use readable::controllers_readable;
pub use rumble::{Motors, PadRumble};
pub use seen::{
    Assessed, HidController, Origin, PadBus, PadSource, RawAccess, Rejection, SeenPad, SeenState,
    assess, hear,
};

pub trait PadLink: Send + Sync {
    fn event(&self, event: InputEvent);
    fn event_at(&self, event: InputEvent, at: Instant) {
        let _ = at;
        self.event(event);
    }
    fn pad(&self, data: PadData);
    fn raw(&self, slot: u8) -> bool;
    fn answered(&self, slot: u8) -> bool;
    fn outputs(&self) -> Vec<(u8, Vec<u8>)>;
    fn rumble(&self, slot: u8) -> Rumble;
    fn unplugged(&self, slot: u8) {
        let _ = slot;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NoLink;

impl PadLink for NoLink {
    fn event(&self, _: InputEvent) {}
    fn pad(&self, _: PadData) {}
    fn raw(&self, _: u8) -> bool {
        false
    }
    fn answered(&self, _: u8) -> bool {
        true
    }
    fn outputs(&self) -> Vec<(u8, Vec<u8>)> {
        Vec::new()
    }
    fn rumble(&self, _: u8) -> Rumble {
        Rumble::OFF
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PadKey {
    pub vendor: u16,
    pub product: u16,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PadChoice {
    #[default]
    Auto,
    Pad(PadKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PadKind {
    Hid,
    XInput,
    Converted(PadNote),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PadLooks {
    Gamepad,
    Joystick,
    NotAPad,
}

const BTN_MISC: u16 = 0x100;
const MOUSE_BUTTONS: std::ops::RangeInclusive<u16> = 0x110..=0x117;
const JOYSTICK_BUTTONS: std::ops::RangeInclusive<u16> = 0x120..=0x12f;
const WHEEL_BUTTONS: std::ops::RangeInclusive<u16> = 0x150..=0x151;
const GAMEPAD_BUTTONS: std::ops::RangeInclusive<u16> = 0x130..=0x13e;
const KEYBOARD_KEYS: usize = 20;

impl PadLooks {
    pub fn from_codes(codes: impl IntoIterator<Item = u16>, mapped: bool) -> Self {
        let (mut keys, mut mouse, mut joystick, mut gamepad) = (0usize, false, false, false);
        for code in codes {
            keys += usize::from(code < BTN_MISC);
            mouse |= MOUSE_BUTTONS.contains(&code);
            joystick |= JOYSTICK_BUTTONS.contains(&code) || WHEEL_BUTTONS.contains(&code);
            gamepad |= GAMEPAD_BUTTONS.contains(&code);
        }
        let keyboard = keys >= KEYBOARD_KEYS;
        if mapped || (gamepad && !keyboard && !mouse) {
            Self::Gamepad
        } else if keyboard || mouse || !(joystick || gamepad) {
            Self::NotAPad
        } else {
            Self::Joystick
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedPad {
    pub key: PadKey,
    pub looks: PadLooks,
    pub kind: PadKind,
    pub active: bool,
}

pub const DECLARE_RETRY: Duration = Duration::from_millis(500);

pub const PERIOD: Duration = Duration::from_millis(1);

pub const IDLE_POLL: Duration = Duration::from_millis(5);

pub const AXIS_DEADZONE: f32 = 0.02;

pub const AXIS_EPSILON: i32 = 64;

#[cfg(target_os = "linux")]
pub use evdev_motors::EvdevMotors;

#[cfg(target_os = "linux")]
mod evdev_motors;
