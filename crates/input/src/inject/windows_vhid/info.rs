use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XusbRumble {
    pub left: u16,
    pub right: u16,
    pub sequence: u32,
}

impl XusbRumble {
    pub fn parse(bytes: &[u8]) -> Result<Self, InputError> {
        let Ok(bytes) = <[u8; size::XUSB_RUMBLE]>::try_from(bytes) else {
            return Err(InputError::Backend(format!(
                "virtual gamepad: the driver returned a rumble of {} bytes",
                bytes.len()
            )));
        };
        Ok(Self {
            left: u16::from_le_bytes([bytes[0], bytes[1]]),
            right: u16::from_le_bytes([bytes[2], bytes[3]]),
            sequence: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        })
    }

    pub fn rumble(&self) -> Rumble {
        Rumble::new(self.left, self.right)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriverInfo {
    pub protocol: u32,
    pub kind: u8,
    pub slot: u8,
    pub active: u8,
}

impl DriverInfo {
    pub fn parse(bytes: &[u8]) -> Result<Self, InputError> {
        if bytes.len() != size::INFO {
            return Err(InputError::GamepadUnavailable(format!(
                "the coroomvhid driver answered the version query with {} bytes: install the \
                 driver that comes with this version of coroom (drivers/windows-vhid/README.md)",
                bytes.len()
            )));
        }
        Ok(Self {
            protocol: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            kind: bytes[4],
            slot: bytes[5],
            active: bytes[6],
        })
    }

    pub fn check(&self) -> Result<(), InputError> {
        if self.protocol != PROTOCOL_VERSION {
            return Err(InputError::GamepadUnavailable(format!(
                "the installed coroomvhid driver speaks protocol version {} and this version \
                 of coroom needs {PROTOCOL_VERSION}: install the driver that comes with this \
                 version (drivers/windows-vhid/README.md)",
                self.protocol
            )));
        }
        let valid = match self.kind {
            KIND_CONTROL => true,
            KIND_XUSB => self.slot < XUSB_SLOTS,
            _ => false,
        };
        if !valid {
            return Err(InputError::GamepadUnavailable(format!(
                "the coroomvhid driver claims class {} with slot {}: reinstall the \
                 driver",
                self.kind, self.slot
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverOp {
    Open,
    Info,
    Create,
    Report,
    Destroy,
    Output,
    Rumble,
}

pub fn driver_error(
    op: DriverOp,
    slot: Option<u8>,
    win32: Option<u32>,
    detail: &str,
) -> InputError {
    let what = match (op, slot) {
        (DriverOp::Open, _) => "open the driver".to_owned(),
        (DriverOp::Info, _) => "query the driver version".to_owned(),
        (DriverOp::Create, Some(slot)) => format!("create the gamepad of slot {slot}"),
        (DriverOp::Report, Some(slot)) => format!("send the state of the gamepad of slot {slot}"),
        (DriverOp::Destroy, Some(slot)) => format!("remove the gamepad of slot {slot}"),
        (DriverOp::Output, _) => "collect the gamepads' rumble".to_owned(),
        (DriverOp::Rumble, _) => "read the rumble of the Xbox 360 gamepads".to_owned(),
        (_, None) => "talk to the driver".to_owned(),
    };
    let why = match win32 {
        Some(5) => {
            "another program is using it (another coroom open as host?) or Windows does not let \
             you: only SYSTEM, administrators and the logged-in user can"
        }
        Some(2 | 3 | 1167 | 1617) => "the device is gone (was the driver disabled or uninstalled?)",
        Some(170) => "another program uses that Xbox 360 gamepad",
        Some(87) => "the driver rejected the data (out of range)",
        Some(1784) => "unexpected data size: the driver and coroom are not the same version",
        Some(1 | 120) => {
            "the driver does not know that command: the driver and coroom are not the same version"
        }
        Some(50) => "Windows did not accept the gamepad descriptor",
        _ => "",
    };
    let why = if why.is_empty() {
        detail.to_owned()
    } else {
        format!("{why} ({detail})")
    };
    InputError::Backend(format!("virtual gamepad: could not {what}: {why}"))
}

pub fn not_installed_error() -> InputError {
    InputError::GamepadUnavailable(format!(
        "the coroomvhid driver is not installed or is disabled: {DRIVER_HELP}"
    ))
}
