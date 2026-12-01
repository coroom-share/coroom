use std::fmt;
use std::time::{Duration, Instant};

use super::dualsense::{BUS_BLUETOOTH, is_dualsense};
use super::{PadKey, PadLooks};

#[cfg(test)]
mod tests;

const BUS_USB: u16 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadBus {
    Usb,
    Bluetooth,
    Unknown,
}

impl PadBus {
    pub fn from_code(bus: u16) -> Self {
        match bus {
            BUS_USB => Self::Usb,
            BUS_BLUETOOTH => Self::Bluetooth,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadSource {
    System,
    Hid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    NotAPad,
    NeedsChoice,
    ReadOverHid,
    NotListed,
    Virtual,
    NoRawCollection,
    CannotOpen,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAPad => "the system lists it but it is a keyboard, mouse or other device",
            Self::NeedsChoice => {
                "it looks like a joystick or wheel: it is used only when chosen by hand"
            }
            Self::ReadOverHid => "the same gamepad is read directly over HID",
            Self::NotListed => {
                "seen over HID but the system gamepad API does not list it: nothing reads it"
            }
            Self::Virtual => "another driver or program built this HID device, not the gamepad",
            Self::NoRawCollection => "its HID gamepad collection has no readable descriptor",
            Self::CannotOpen => "its HID collection cannot be opened (another program holds it)",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeenState {
    Active,
    Ready,
    Rejected(Rejection),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenPad {
    pub key: PadKey,
    pub bus: PadBus,
    pub source: PadSource,
    pub state: SeenState,
    pub last_input: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawAccess {
    Open,
    Refused,
    Missing,
    Unprobed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidController {
    pub id: u64,
    pub key: PadKey,
    pub bus: u16,
    pub from_device: bool,
    pub access: RawAccess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Listed(usize),
    Direct(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessed {
    pub pad: SeenPad,
    pub origin: Origin,
}

impl Assessed {
    pub fn usable(&self) -> bool {
        !matches!(
            (self.origin, self.pad.state),
            (Origin::Direct(_), SeenState::Rejected(_))
                | (_, SeenState::Rejected(Rejection::ReadOverHid))
        )
    }
}

pub fn hear<S: PartialEq>(
    heard: &mut Vec<(S, Instant)>,
    source: S,
    now: Instant,
    refresh: Duration,
) -> bool {
    match heard.iter_mut().find(|(seen, _)| *seen == source) {
        Some((_, at)) if now.saturating_duration_since(*at) < refresh => false,
        Some((_, at)) => {
            *at = now;
            true
        }
        None => {
            heard.push((source, now));
            true
        }
    }
}

fn same_device(a: &PadKey, b: &PadKey) -> bool {
    a.vendor == b.vendor && a.product == b.product
}

fn direct_state(hid: &HidController) -> Option<SeenState> {
    let rejected = |reason| Some(SeenState::Rejected(reason));
    match hid.access {
        RawAccess::Open => Some(SeenState::Ready),
        RawAccess::Refused => rejected(Rejection::CannotOpen),
        RawAccess::Missing if !hid.from_device => rejected(Rejection::Virtual),
        RawAccess::Missing => rejected(Rejection::NoRawCollection),
        RawAccess::Unprobed => None,
    }
}

pub fn assess(hid: &[HidController], listed: &[(PadKey, PadLooks)]) -> Vec<Assessed> {
    let direct = |hid: &&HidController| is_dualsense(hid.key.vendor, hid.key.product);
    let read_over_hid = |key: &PadKey| {
        hid.iter()
            .filter(direct)
            .any(|hid| hid.access == RawAccess::Open && same_device(&hid.key, key))
    };
    let system = listed.iter().enumerate().map(|(index, (key, looks))| {
        let state = match looks {
            _ if read_over_hid(key) => SeenState::Rejected(Rejection::ReadOverHid),
            PadLooks::Gamepad => SeenState::Ready,
            PadLooks::Joystick => SeenState::Rejected(Rejection::NeedsChoice),
            PadLooks::NotAPad => SeenState::Rejected(Rejection::NotAPad),
        };
        Assessed {
            pad: SeenPad {
                key: key.clone(),
                bus: PadBus::Unknown,
                source: PadSource::System,
                state,
                last_input: None,
            },
            origin: Origin::Listed(index),
        }
    });
    let over_hid = hid.iter().filter_map(|hid| {
        let state = match direct_state(hid).filter(|_| direct(&hid)) {
            Some(state) => state,
            None if listed.iter().any(|(key, _)| same_device(key, &hid.key)) => return None,
            None => SeenState::Rejected(Rejection::NotListed),
        };
        Some(Assessed {
            pad: SeenPad {
                key: hid.key.clone(),
                bus: PadBus::from_code(hid.bus),
                source: PadSource::Hid,
                state,
                last_input: None,
            },
            origin: Origin::Direct(hid.id),
        })
    });
    system.chain(over_hid).collect()
}
