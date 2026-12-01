use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::keymap::evdev as codes;
use crate::{GamepadAxis, GamepadButton, GuestId, InputError, InputEvent, MouseButton, Rumble};
use coroom_proto::input::{GamepadDevice, GamepadTransport};

#[cfg(all(target_os = "linux", feature = "linux-portal"))]
pub mod linux;
#[cfg(all(target_os = "linux", feature = "linux-portal"))]
pub mod uhid;
#[cfg(all(target_os = "linux", feature = "linux-portal"))]
pub mod usbip;
#[cfg(all(target_os = "windows", feature = "windows-sendinput"))]
pub mod windows;
#[cfg(feature = "windows-vhid")]
pub mod windows_vhid;
#[cfg(all(target_os = "linux", feature = "linux-portal"))]
pub mod xkb;

#[cfg(test)]
mod tests;

mod keys;
mod null;
mod pad_tracker;
mod pressed;
mod ready;
mod recording;
mod recording_sink;
mod repeat;
pub use keys::{GamepadToKeys, KEYS_THRESHOLD};
pub use null::NullSink;
pub use pad_tracker::PadTracker;
pub use pressed::PressedKeys;
pub use ready::{remote_control_ready, virtual_pads_ready};
pub use recording::{Recorded, RecordingSink};
pub use repeat::KeyRepeat;

pub trait InputSink: Send {
    fn inject(&mut self, event: &InputEvent, guest: GuestId) -> Result<(), InputError>;

    fn inject_batch(
        &mut self,
        events: &[InputEvent],
        guest: GuestId,
        errors: &mut Vec<InputError>,
    ) -> usize {
        let mut applied = 0;
        for event in events {
            match self.inject(event, guest) {
                Ok(()) => applied += 1,
                Err(err) => errors.push(err),
            }
        }
        applied
    }

    fn tick(&mut self, now: Instant) -> Option<Instant> {
        let _ = now;
        None
    }

    fn release_all(&mut self, guest: GuestId) -> Result<(), InputError>;

    fn assign_gamepad(&mut self, slot: u8) -> Result<(), InputError>;

    fn release_gamepad(&mut self, slot: u8) -> Result<(), InputError>;

    fn prepare(&mut self) {}

    fn replace_eis(&mut self, eis: EisProvider) {
        let _ = eis;
    }

    fn host_cursor(&mut self, at: Option<(u16, u16)>) {
        let _ = at;
    }

    fn describe(&self) -> String;

    fn connect_raw(&mut self, slot: u8, device: &GamepadDevice) -> Result<(), InputError> {
        let _ = (slot, device);
        Err(InputError::Unsupported(
            "this host does not recreate raw gamepads".to_owned(),
        ))
    }

    fn raw_report(&mut self, slot: u8, data: &[u8]) -> Result<(), InputError> {
        let _ = data;
        Err(InputError::NoSuchSlot(slot))
    }

    fn disconnect_raw(&mut self, slot: u8) -> Result<(), InputError> {
        let _ = slot;
        Ok(())
    }

    fn take_outputs(&mut self) -> Vec<(u8, Vec<u8>)> {
        Vec::new()
    }

    fn take_rumble(&mut self) -> Vec<(u8, Rumble)> {
        Vec::new()
    }
}

#[derive(Debug)]
pub struct EisConnection {
    #[cfg(unix)]
    pub fd: std::os::fd::OwnedFd,
    pub area: PointerArea,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PointerArea {
    #[default]
    Unknown,
    Monitor {
        x: i32,
        y: i32,
        mapping_id: Option<String>,
    },
    Window {
        width: u32,
        height: u32,
    },
}

pub type EisProvider = Box<dyn FnOnce() -> Result<EisConnection, String> + Send>;

#[derive(Default)]
pub struct SinkOptions {
    pub gamepad_to_keys: bool,
    pub eis: Option<EisProvider>,
}

pub fn platform_sink(options: SinkOptions) -> Box<dyn InputSink> {
    #[cfg(all(target_os = "linux", feature = "linux-portal"))]
    {
        let _ = options.gamepad_to_keys;
        Box::new(linux::LinuxSink::new(options.eis))
    }
    #[cfg(all(target_os = "windows", feature = "windows-sendinput"))]
    {
        let _ = options.eis;
        let sink = windows::SendInputSink::new();
        if options.gamepad_to_keys {
            Box::new(GamepadToKeys::new(sink))
        } else {
            Box::new(sink)
        }
    }
    #[cfg(not(any(
        all(target_os = "linux", feature = "linux-portal"),
        all(target_os = "windows", feature = "windows-sendinput")
    )))]
    {
        let _ = options;
        Box::new(NullSink::new(
            "no injection backend built for this platform",
        ))
    }
}

pub fn status() -> Vec<String> {
    #[cfg(all(target_os = "linux", feature = "linux-portal"))]
    {
        linux::status()
    }
    #[cfg(all(target_os = "windows", feature = "windows-sendinput"))]
    {
        windows::status()
    }
    #[cfg(not(any(
        all(target_os = "linux", feature = "linux-portal"),
        all(target_os = "windows", feature = "windows-sendinput")
    )))]
    {
        vec!["no injection backend built for this platform".to_owned()]
    }
}
