use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use coroom_proto::hid::{self, HidSummary};
use coroom_proto::input::{GamepadDevice, GamepadTransport};

use crate::{GamepadAxis, GamepadButton, GuestId, InputError, InputEvent, Rumble};

#[cfg(test)]
mod tests;

mod bits;
mod feedback;
mod gamepads;
mod info;
mod pacer;
mod raw;
mod requests;
mod state;
pub use bits::{PadReport, button_bit, xinput_bit};
pub use gamepads::VhidGamepads;
pub use info::{DriverInfo, DriverOp, XusbRumble, driver_error, not_installed_error};
pub use pacer::{ReportPacer, Target, VhidDevice, Wire};
pub use requests::{
    DriverOutput, PadSpec, XusbState, create_request, input_request, normalize_output, parse_output,
};
use state::*;

pub const PROTOCOL_VERSION: u32 = 4;

pub const DRIVER_PADS: u8 = 8;

pub const XUSB_SLOTS: u8 = 4;

pub const HARDWARE_ID: &str = r"Root\coroomvhid";

pub const XUSB_HARDWARE_ID: &str = r"Root\coroomxusb";

pub const INTERFACE_GUID: u128 = 0x7C6B2C3E_55D1_4C7A_9C4B_2E0B6F1D8A41;

pub const MAX_REPORT: usize = 512;

pub const MAX_FEATURES: usize = 32;

pub const MAX_FEATURE_BYTES: usize = 8 * 1024;

pub mod ioctl {
    pub const GET_INFO: u32 = 0x0022_E400;
    pub const CREATE: u32 = 0x0022_E404;
    pub const DESTROY: u32 = 0x0022_E408;
    pub const INPUT: u32 = 0x0022_E40C;
    pub const TAKE_OUTPUT: u32 = 0x0022_E410;
    pub const XUSB_ACTIVATE: u32 = 0x0022_E440;
    pub const XUSB_DEACTIVATE: u32 = 0x0022_E444;
    pub const XUSB_STATE: u32 = 0x0022_E448;
    pub const XUSB_RUMBLE: u32 = 0x0022_E44C;
}

pub const KIND_CONTROL: u8 = 0;

pub const KIND_XUSB: u8 = 1;

pub const OUTPUT_REPORT: u8 = 1;

pub const OUTPUT_FEATURE: u8 = 2;

pub mod size {
    pub const INFO: usize = 8;
    pub const CREATE: usize = 16;
    pub const INPUT: usize = 4;
    pub const OUTPUT_HEADER: usize = 8;
    pub const XUSB_ID: usize = 4;
    pub const XUSB_STATE: usize = 12;
    pub const XUSB_RUMBLE: usize = 8;
}

pub const XBOX360_VENDOR: u16 = 0x045E;

pub const XBOX360_PRODUCT: u16 = 0x028E;

pub const REPORT_ID: u8 = 1;

pub const REPORT_LEN: usize = 16;

pub const AXIS_MAX: i16 = 32767;

pub const HAT_NULL: u8 = 8;

pub const GENERIC_DESCRIPTOR: [u8; 85] = [
    0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, 0x85, 0x01, 0x05, 0x09, 0x19, 0x01, 0x29, 0x10, 0x15, 0x00,
    0x25, 0x01, 0x75, 0x01, 0x95, 0x10, 0x81, 0x02, 0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x09, 0x33,
    0x09, 0x34, 0x16, 0x01, 0x80, 0x26, 0xFF, 0x7F, 0x75, 0x10, 0x95, 0x04, 0x81, 0x02, 0x09, 0x32,
    0x09, 0x35, 0x15, 0x00, 0x26, 0xFF, 0x7F, 0x95, 0x02, 0x81, 0x02, 0x09, 0x39, 0x15, 0x00, 0x25,
    0x07, 0x35, 0x00, 0x46, 0x3B, 0x01, 0x65, 0x14, 0x75, 0x04, 0x95, 0x01, 0x81, 0x42, 0x65, 0x00,
    0x45, 0x00, 0x81, 0x03, 0xC0,
];

pub const REPORT_INTERVAL: Duration = Duration::from_millis(2);

pub const WATCHDOG: Duration = Duration::from_millis(1000);

pub const KEEPALIVE_INTERVAL: Duration = Duration::from_millis(250);

pub mod offset {
    pub const BUTTONS: usize = 1;
    pub const X: usize = 3;
    pub const Y: usize = 5;
    pub const RX: usize = 7;
    pub const RY: usize = 9;
    pub const Z: usize = 11;
    pub const RZ: usize = 13;
    pub const HAT: usize = 15;
}

pub const DRIVER_HELP: &str = "install coroom's virtual gamepad driver (guide in \
    drivers/windows-vhid/README.md); meanwhile `coroom host --gamepad-to-keys` turns \
    gamepads into keys";

pub fn driver_pad(slot: u8) -> Result<u8, InputError> {
    if (1..=DRIVER_PADS).contains(&slot) {
        Ok(slot - 1)
    } else {
        Err(InputError::NoSuchSlot(slot))
    }
}

#[cfg(target_os = "windows")]
pub use driver::{DriverHandle, open, ready, status};

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod driver;
