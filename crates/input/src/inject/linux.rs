use std::collections::{BTreeMap, BTreeSet};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use evdev::uinput::VirtualDevice;
use evdev::{
    AbsInfo, AbsoluteAxisCode, AttributeSet, BusType, EventSummary, EventType, FFEffectCode,
    FFEffectKind, InputId, KeyCode, UInputCode,
};
use reis::ei;
use reis::event::{DeviceCapability, EiEvent};
use tracing::{debug, warn};

use super::uhid::UhidPad;
use super::usbip::UsbPad;
use super::xkb::{KeyboardState, TextKeymap, Typing};
use super::{EisConnection, EisProvider, InputSink, PadTracker, PointerArea, PressedKeys};
use crate::keymap::evdev as codes;
use crate::{
    EventClass, GamepadAxis, GamepadButton, GuestId, InputError, InputEvent, MouseButton, Rumble,
};
use coroom_proto::input::{GamepadDevice, GamepadTransport};

#[cfg(test)]
mod tests;

mod ei_input;
mod ei_loop;
mod ei_queue;
mod ei_write;
mod pointer;
mod portal;
mod rumble;
mod sink;
mod sink_input;
mod sink_raw;
mod uinput;
mod virtual_pad;
use ei_input::*;
use ei_loop::*;
use pointer::*;
use portal::*;
pub use rumble::UinputRumble;
pub use sink::LinuxSink;
use uinput::*;
pub use uinput::{
    FF_EFFECTS_MAX, PadIdentity, UINPUT_NAME_MAX, axis_value, create_gamepad, create_gamepad_as,
    uinput_name,
};
use virtual_pad::*;

pub const UINPUT_HELP: &str = "cannot open /dev/uinput to create the virtual gamepad. Install \
    coroom's udev rule and log in again:\n  echo 'KERNEL==\"uinput\", \
    SUBSYSTEM==\"misc\", TAG+=\"uaccess\", OPTIONS+=\"static_node=uinput\"' | sudo tee \
    /etc/udev/rules.d/60-coroom-uinput.rules && sudo udevadm control --reload && sudo udevadm \
    trigger\n(Flatpak also needs --device=all)";

pub const GAMEPAD_VENDOR: u16 = 0x045e;
pub const GAMEPAD_PRODUCT: u16 = 0x028e;

const EI_DEVICE_WAIT: Duration = Duration::from_secs(5);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn monotonic_us() -> u64 {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    (now.tv_sec as u64).saturating_mul(1_000_000) + (now.tv_nsec as u64) / 1000
}

fn all_or_nothing<D: PartialEq + Copy>(
    events: &[InputEvent],
    target: impl FnMut(&InputEvent) -> Result<Option<D>, InputError>,
    mut queue: impl FnMut(D, &InputEvent),
) -> Result<Vec<D>, InputError> {
    let targets = events.iter().map(target).collect::<Result<Vec<_>, _>>()?;
    let mut touched = Vec::with_capacity(4);
    for (device, event) in targets.into_iter().zip(events) {
        let Some(device) = device else {
            continue;
        };
        queue(device, event);
        if !touched.contains(&device) {
            touched.push(device);
        }
    }
    Ok(touched)
}

pub fn status() -> Vec<String> {
    use ashpd::desktop::remote_desktop::{DeviceType, RemoteDesktop};

    let portal = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| err.to_string())
        .and_then(|runtime| {
            runtime.block_on(async {
                let probe = async {
                    let proxy = RemoteDesktop::new().await.map_err(portal_error)?;
                    let devices = proxy.available_device_types().await.unwrap_or_default();
                    Ok::<_, String>((proxy.version(), devices))
                };
                tokio::time::timeout(Duration::from_secs(3), probe)
                    .await
                    .unwrap_or_else(|_| {
                        Err("the RemoteDesktop portal did not answer in time".into())
                    })
            })
        });
    let keyboard = match portal {
        Ok((version, devices)) => {
            let mut kinds = Vec::new();
            if devices.contains(DeviceType::Keyboard) {
                kinds.push("keyboard");
            }
            if devices.contains(DeviceType::Pointer) {
                kinds.push("pointer");
            }
            format!(
                "keyboard and mouse: RemoteDesktop portal version {version} ({}); libei {}",
                if kinds.is_empty() {
                    "no devices announced".to_owned()
                } else {
                    kinds.join(" and ")
                },
                if version >= 2 {
                    "available (ConnectToEIS)"
                } else {
                    "unavailable: version 2 is needed (xdg-desktop-portal 1.17)"
                }
            )
        }
        Err(err) => format!("keyboard and mouse: unavailable ({err})"),
    };
    let pads = match std::fs::OpenOptions::new().write(true).open("/dev/uinput") {
        Ok(_) => "gamepads: /dev/uinput accessible (uinput, as Xbox 360 gamepads)".to_owned(),
        Err(err) => {
            format!(
                "gamepads: /dev/uinput not accessible ({err}); install the udev rule of the README"
            )
        }
    };
    let raw = match std::fs::OpenOptions::new().write(true).open("/dev/uhid") {
        Ok(_) => "raw gamepads: /dev/uhid accessible (UHID, identical to the guest's)".to_owned(),
        Err(err) => format!(
            "raw gamepads: /dev/uhid not accessible ({err}); they will go converted to Xbox 360 until \
             the udev rule of the README is installed"
        ),
    };
    vec![keyboard, pads, raw]
}
