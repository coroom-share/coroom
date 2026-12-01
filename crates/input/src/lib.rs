use std::fmt;

pub mod android;
pub mod capture;
pub mod gamepad;
#[cfg(all(target_os = "linux", feature = "linux-portal"))]
pub mod hidraw;
pub mod hidtrace;
#[cfg(target_os = "windows")]
pub mod hidwin;
pub mod inject;
pub mod keymap;
pub mod script;
pub mod send;
pub mod touch;

pub use coroom_proto::input::{
    EventClass, GamepadAxis, GamepadButton, GamepadKind, InputEvent, MouseButton,
};
pub use inject::{InputSink, NullSink, Recorded, RecordingSink};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GuestId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rumble {
    pub strong: u16,
    pub weak: u16,
}

impl Rumble {
    pub const OFF: Rumble = Rumble { strong: 0, weak: 0 };

    pub const fn new(strong: u16, weak: u16) -> Self {
        Self { strong, weak }
    }

    pub const fn is_on(self) -> bool {
        self.strong != 0 || self.weak != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    NotPermitted(GuestId),
    PermissionDenied,
    NotReady(String),
    GamepadUnavailable(String),
    NoSuchSlot(u8),
    Uinput(String),
    Unsupported(String),
    Backend(String),
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputError::NotPermitted(guest) => {
                write!(f, "guest {} is not allowed that input", guest.0)
            }
            InputError::PermissionDenied => {
                f.write_str("the system input permission was denied (RemoteDesktop portal)")
            }
            InputError::NotReady(what) => write!(f, "input is not ready yet: {what}"),
            InputError::GamepadUnavailable(what) => {
                write!(f, "virtual gamepad unavailable: {what}")
            }
            InputError::NoSuchSlot(slot) => write!(f, "gamepad slot {slot} is not assigned"),
            InputError::Uinput(what) => write!(f, "{what}"),
            InputError::Unsupported(what) => write!(f, "input unavailable: {what}"),
            InputError::Backend(what) => write!(f, "input backend error: {what}"),
        }
    }
}

impl std::error::Error for InputError {}

pub fn max_gamepads() -> u8 {
    std::env::var("COROOM_MAX_GAMEPADS")
        .ok()
        .and_then(|value| value.trim().parse::<u8>().ok())
        .map_or(coroom_proto::input::DEFAULT_GAMEPAD_SLOTS, |slots| {
            slots.clamp(1, coroom_proto::input::MAX_GAMEPAD_SLOTS)
        })
}
