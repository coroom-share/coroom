use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PadNote {
    NoRawInterface,
    NoPermission,
    HeldElsewhere,
    NotThisSystem,
    RawBroke,
    NotAGamepad,
    NeedsKeyboardMouse,
    HostCouldNotCreate,
    PassthroughStopped,
    Unknown,
}

const NOTES: [PadNote; 9] = [
    PadNote::NoRawInterface,
    PadNote::NoPermission,
    PadNote::HeldElsewhere,
    PadNote::NotThisSystem,
    PadNote::RawBroke,
    PadNote::NotAGamepad,
    PadNote::NeedsKeyboardMouse,
    PadNote::HostCouldNotCreate,
    PadNote::PassthroughStopped,
];

impl PadNote {
    pub const fn wire(self) -> &'static str {
        match self {
            PadNote::NoRawInterface => "the gamepad has no raw HID interface on the guest machine",
            PadNote::NoPermission => "the guest has no permission to read the gamepad raw",
            PadNote::HeldElsewhere => "another app on the guest machine holds the gamepad",
            PadNote::NotThisSystem => "the guest does not send raw gamepads from this system yet",
            PadNote::RawBroke => "the raw reading of the gamepad broke on the guest machine",
            PadNote::NotAGamepad => "its descriptor does not declare a gamepad",
            PadNote::NeedsKeyboardMouse => {
                "it also declares a keyboard or mouse and the guest has no keyboard and mouse \
                 permission"
            }
            PadNote::HostCouldNotCreate => "the host could not create the gamepad identical",
            PadNote::PassthroughStopped => "the passthrough gamepad stopped accepting its reports",
            PadNote::Unknown => "",
        }
    }

    pub fn of(text: &str) -> PadNote {
        let text = text.trim().trim_end_matches(['.', ' ']);
        NOTES
            .into_iter()
            .find(|note| text.starts_with(note.wire()))
            .unwrap_or(PadNote::Unknown)
    }
}

impl fmt::Display for PadNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PadNote::Unknown => f.write_str("no reason given"),
            other => f.write_str(other.wire()),
        }
    }
}
