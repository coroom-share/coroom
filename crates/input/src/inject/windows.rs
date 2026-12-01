#![allow(unsafe_code)]

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{PoisonError, RwLock};
use std::time::Instant;

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, MOUSE_EVENT_FLAGS,
    MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_MOVE_NOCOALESCE,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL,
    MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SPI_GETKEYBOARDDELAY,
    SPI_GETKEYBOARDSPEED, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetCursorPos, SystemParametersInfoW,
    XBUTTON1, XBUTTON2,
};

#[cfg(feature = "windows-vhid")]
use super::windows_vhid::{self, DriverHandle, VhidGamepads};
use super::{InputSink, KeyRepeat, PressedKeys};
use crate::keymap::scancode_from_evdev;
use crate::{EventClass, GuestId, InputError, InputEvent, MouseButton};
#[cfg(feature = "windows-vhid")]
use coroom_proto::input::GamepadDevice;

mod cursor;
mod inputs;
mod segment;
mod sink;
use cursor::place_cursor;
pub use cursor::{PointerArea, PointerAreaSource, set_pointer_area_source};

pub const GAMEPAD_HELP: &str = "Windows has no user-mode API to create a virtual gamepad: \
    coroom's virtual gamepad driver is needed (drivers/windows-vhid/README.md). Without it, \
    `coroom host --gamepad-to-keys` turns gamepads into keys with a fixed profile";

pub fn status() -> Vec<String> {
    vec![
        "keyboard and mouse: SendInput (scancodes and uncoalesced mouse)".to_owned(),
        pads_status(),
    ]
}

#[cfg(feature = "windows-vhid")]
fn pads_status() -> String {
    windows_vhid::status()
}

#[cfg(not(feature = "windows-vhid"))]
fn pads_status() -> String {
    format!("gamepads: built without the windows-vhid feature. {GAMEPAD_HELP}")
}

fn system_key_repeat() -> (u32, u32) {
    let (mut delay, mut speed): (u32, u32) = (1, 31);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETKEYBOARDDELAY,
            0,
            Some((&raw mut delay).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let _ = SystemParametersInfoW(
            SPI_GETKEYBOARDSPEED,
            0,
            Some((&raw mut speed).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    (delay, speed)
}

pub struct SendInputSink {
    pressed: PressedKeys,
    repeat: KeyRepeat,
    inputs: Vec<INPUT>,
    annotated: Vec<InputEvent>,
    #[cfg(feature = "windows-vhid")]
    pads: Option<VhidGamepads<DriverHandle>>,
}

impl Default for SendInputSink {
    fn default() -> Self {
        Self::new()
    }
}

impl SendInputSink {
    pub fn new() -> Self {
        let (delay, speed) = system_key_repeat();
        Self {
            pressed: PressedKeys::default(),
            repeat: KeyRepeat::from_windows_settings(delay, speed),
            inputs: Vec::with_capacity(64),
            annotated: Vec::with_capacity(16),
            #[cfg(feature = "windows-vhid")]
            pads: None,
        }
    }

    fn kbm_batch(
        &mut self,
        run: &[InputEvent],
        guest: GuestId,
        errors: &mut Vec<InputError>,
    ) -> usize {
        let mut applied = 0;
        let mut start = 0;
        for (index, event) in run.iter().enumerate() {
            if let InputEvent::MouseMoveAbsolute { x, y } = *event {
                let before = errors.len();
                applied += self.kbm_segment(&run[start..=index], guest, errors);
                if errors.len() == before {
                    place_cursor(x, y);
                }
                start = index + 1;
            }
        }
        if start < run.len() {
            applied += self.kbm_segment(&run[start..], guest, errors);
        }
        applied
    }
}
