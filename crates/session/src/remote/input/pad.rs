use coroom_transport::proto::control::{PAD_REASON_MAX, display_text};
use coroom_transport::proto::hid;
use coroom_transport::proto::input::{GamepadDevice, GamepadTransport, MAX_PAD_NAME, PadNote};

use crate::Permissions;
use crate::remote::{GuestPad, PadTransport};

pub(super) const RAW_FAILURES: u32 = 20;
const NAME_BYTES: usize = MAX_PAD_NAME * 4;

pub(super) struct PadState {
    pub(super) slot: u8,
    pub(super) device: GamepadDevice,
    pub(super) active: bool,
    pub(super) note: Option<PadNote>,
    pub(super) raw_failures: u32,
}

impl PadState {
    pub(super) fn new(slot: u8, device: GamepadDevice) -> Self {
        Self {
            slot,
            device,
            active: false,
            note: None,
            raw_failures: 0,
        }
    }

    pub(super) fn status(&self) -> GuestPad {
        GuestPad {
            name: display_text(&self.device.name, NAME_BYTES),
            vendor: self.device.vendor,
            product: self.device.product,
            transport: match self.device.transport {
                GamepadTransport::Hid { .. } => PadTransport::Hid,
                GamepadTransport::XInput => PadTransport::XInput,
                GamepadTransport::Converted { .. } => PadTransport::Converted,
            },
            raw: self.active,
            note: self.note,
        }
    }

    pub(super) fn guest_sends_raw(&self) -> bool {
        self.active && matches!(self.device.transport, GamepadTransport::Hid { .. })
    }
}

pub(super) fn guest_reason(reason: &str) -> String {
    let first = reason.split_once('\n').map_or(reason, |(first, _)| first);
    let first = first.split_once(". ").map_or(first, |(first, _)| first);
    display_text(first.trim_end_matches([':', '.', ' ']), PAD_REASON_MAX)
}

pub(super) fn check_device(
    device: &GamepadDevice,
    permissions: &Permissions,
) -> Result<(), PadNote> {
    match &device.transport {
        GamepadTransport::Hid { descriptor, .. } => {
            let summary = hid::parse(descriptor).map_err(|err| {
                tracing::info!(error = %err, "the guest gamepad descriptor does not parse");
                PadNote::NotAGamepad
            })?;
            if !summary.has_controller() {
                return Err(PadNote::NotAGamepad);
            }
            if summary.has_keyboard_or_mouse() && !permissions.keyboard_mouse {
                return Err(PadNote::NeedsKeyboardMouse);
            }
            Ok(())
        }
        GamepadTransport::XInput => Ok(()),
        GamepadTransport::Converted { reason } => {
            let note = PadNote::of(reason);
            if note == PadNote::Unknown {
                tracing::info!(%reason, "the guest sends its gamepad converted");
            }
            Err(note)
        }
    }
}
