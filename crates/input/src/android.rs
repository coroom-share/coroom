use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_proto::input::{GamepadDevice, GamepadTransport, PadData};
use tracing::debug;

use crate::gamepad::{
    AxisFilter, ConnectedPad, DECLARE_RETRY, Motors, PadChoice, PadKey, PadKind, PadLink, PadLooks,
    PadNote, PadRumble, pick_index, stick_value, trigger_value,
};
use crate::keymap::evdev;
use crate::{GamepadAxis, GamepadButton, GamepadKind, InputEvent, Rumble};

#[cfg(test)]
mod tests;

mod axes;
mod device;
mod events;
mod keycodes;
mod slots;
pub use axes::PadAxes;
use device::*;
pub use keycodes::KEYCODES;

pub mod keycode {
    pub const KEYCODE_BACK: i32 = 4;
    pub const KEYCODE_DPAD_UP: i32 = 19;
    pub const KEYCODE_DPAD_DOWN: i32 = 20;
    pub const KEYCODE_DPAD_LEFT: i32 = 21;
    pub const KEYCODE_DPAD_RIGHT: i32 = 22;
    pub const KEYCODE_MENU: i32 = 82;
    pub const KEYCODE_BUTTON_A: i32 = 96;
    pub const KEYCODE_BUTTON_B: i32 = 97;
    pub const KEYCODE_BUTTON_X: i32 = 99;
    pub const KEYCODE_BUTTON_Y: i32 = 100;
    pub const KEYCODE_BUTTON_L1: i32 = 102;
    pub const KEYCODE_BUTTON_R1: i32 = 103;
    pub const KEYCODE_BUTTON_L2: i32 = 104;
    pub const KEYCODE_BUTTON_R2: i32 = 105;
    pub const KEYCODE_BUTTON_THUMBL: i32 = 106;
    pub const KEYCODE_BUTTON_THUMBR: i32 = 107;
    pub const KEYCODE_BUTTON_START: i32 = 108;
    pub const KEYCODE_BUTTON_SELECT: i32 = 109;
    pub const KEYCODE_BUTTON_MODE: i32 = 110;
}

pub mod axis {
    pub const AXIS_X: i32 = 0;
    pub const AXIS_Y: i32 = 1;
    pub const AXIS_Z: i32 = 11;
    pub const AXIS_RZ: i32 = 14;
    pub const AXIS_HAT_X: i32 = 15;
    pub const AXIS_HAT_Y: i32 = 16;
    pub const AXIS_LTRIGGER: i32 = 17;
    pub const AXIS_RTRIGGER: i32 = 18;
    pub const AXIS_GAS: i32 = 22;
    pub const AXIS_BRAKE: i32 = 23;
}

pub fn evdev_from_android(keycode: i32, scancode: i32) -> Option<u16> {
    if let Ok(scancode) = u16::try_from(scancode)
        && scancode > 0
        && usize::from(scancode) < evdev::KEY_LIMIT
    {
        return Some(scancode);
    }
    KEYCODES
        .iter()
        .find(|(android, _)| *android == keycode)
        .map(|(_, code)| *code)
}

pub fn pad_button(keycode: i32) -> Option<GamepadButton> {
    use keycode::*;
    Some(match keycode {
        KEYCODE_BUTTON_A => GamepadButton::A,
        KEYCODE_BUTTON_B => GamepadButton::B,
        KEYCODE_BUTTON_X => GamepadButton::X,
        KEYCODE_BUTTON_Y => GamepadButton::Y,
        KEYCODE_BUTTON_L1 => GamepadButton::LeftBumper,
        KEYCODE_BUTTON_R1 => GamepadButton::RightBumper,
        KEYCODE_BUTTON_SELECT | KEYCODE_BACK => GamepadButton::Back,
        KEYCODE_BUTTON_START | KEYCODE_MENU => GamepadButton::Start,
        KEYCODE_BUTTON_MODE => GamepadButton::Guide,
        KEYCODE_BUTTON_THUMBL => GamepadButton::LeftStick,
        KEYCODE_BUTTON_THUMBR => GamepadButton::RightStick,
        _ => return None,
    })
}

pub fn event_instant(event_time_ms: u64, uptime_ms: u64) -> Instant {
    let now = Instant::now();
    let age = Duration::from_millis(uptime_ms.saturating_sub(event_time_ms));
    now.checked_sub(age).unwrap_or(now)
}

pub const CONVERTED_REASON: &str = PadNote::NotThisSystem.wire();

pub const CONVERTED_KIND: PadNote = PadNote::NotThisSystem;

pub trait AndroidMotors: Send {
    fn set(&mut self, device_id: i32, slot: u8, rumble: Rumble) -> Result<(), String>;
}

struct DeviceMotors<'a> {
    motors: &'a mut dyn AndroidMotors,
    device_id: i32,
    slot: u8,
}

impl Motors for DeviceMotors<'_> {
    fn set(&mut self, rumble: Rumble) -> Result<(), String> {
        self.motors.set(self.device_id, self.slot, rumble)
    }
}

const RUMBLE_HELP: &str = "Android does not give the app the motors of that gamepad";

const DPAD: [GamepadButton; 4] = [
    GamepadButton::DPadUp,
    GamepadButton::DPadDown,
    GamepadButton::DPadLeft,
    GamepadButton::DPadRight,
];

#[derive(Debug)]
struct Device {
    key: PadKey,
    buttons: [bool; GamepadButton::ALL.len()],
    dpad_keys: [bool; 4],
    dpad_hat: [bool; 4],
    trigger_keys: [bool; 2],
    analog_triggers: [bool; 2],
    triggers: [f32; 2],
}

pub struct AndroidPads {
    link: Arc<dyn PadLink>,
    motors: Box<dyn AndroidMotors>,
    choice: PadChoice,
    slot: Option<u8>,
    devices: Vec<(i32, Device)>,
    announced: Option<(u8, i32)>,
    axes: AxisFilter,
    rumble: Option<PadRumble>,
    declared: Option<(PadData, Instant)>,
}

impl std::fmt::Debug for AndroidPads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AndroidPads")
            .field("choice", &self.choice)
            .field("slot", &self.slot)
            .field("devices", &self.devices)
            .field("announced", &self.announced)
            .finish_non_exhaustive()
    }
}
