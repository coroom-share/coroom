use serde::{Deserialize, Serialize};

use super::{InputWireError, MAX_FEATURE_BYTES, MAX_FEATURES, MAX_PAD_NAME, MAX_PADS};
use crate::hid::{MAX_DESCRIPTOR, MAX_REPORT_BYTES};

const MAX_REASON: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GamepadTransport {
    Hid {
        descriptor: Vec<u8>,
        features: Vec<(u8, Vec<u8>)>,
    },
    XInput,
    Converted {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GamepadDevice {
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub bus: u16,
    pub transport: GamepadTransport,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PadData {
    Device { slot: u8, device: GamepadDevice },
    Report { slot: u8, data: Vec<u8> },
}

impl PadData {
    pub const fn slot(&self) -> u8 {
        match self {
            PadData::Device { slot, .. } | PadData::Report { slot, .. } => *slot,
        }
    }

    pub fn check(&self) -> Result<(), InputWireError> {
        let fail = match self {
            PadData::Report { data, .. } => (data.is_empty() || data.len() > MAX_REPORT_BYTES)
                .then_some("gamepad report empty or too large"),
            PadData::Device { device, .. } if device.name.chars().count() > MAX_PAD_NAME => {
                Some("gamepad name too long")
            }
            PadData::Device { device, .. } => match &device.transport {
                GamepadTransport::Hid { descriptor, .. }
                    if descriptor.is_empty() || descriptor.len() > MAX_DESCRIPTOR =>
                {
                    Some("gamepad descriptor empty or too large")
                }
                GamepadTransport::Hid { features, .. } => (features.len() > MAX_FEATURES
                    || features.iter().map(|(_, data)| data.len()).sum::<usize>()
                        > MAX_FEATURE_BYTES
                    || features
                        .iter()
                        .any(|(_, data)| data.len() > MAX_REPORT_BYTES))
                .then_some("too many feature reports"),
                GamepadTransport::Converted { reason } => {
                    (reason.chars().count() > MAX_REASON).then_some("reason too long")
                }
                GamepadTransport::XInput => None,
            },
        };
        fail.map_or(Ok(()), |what| Err(InputWireError::Pad(what.to_owned())))
    }
}

pub(super) fn check_pads(pads: &[PadData]) -> Result<(), InputWireError> {
    if pads.len() > MAX_PADS {
        return Err(InputWireError::Pad(format!(
            "{} gamepad entries in one message (at most {MAX_PADS})",
            pads.len()
        )));
    }
    pads.iter().try_for_each(PadData::check)
}
