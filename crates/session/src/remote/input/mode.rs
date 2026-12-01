use coroom_input::InputError;
use coroom_transport::proto::input::{GamepadTransport, PadNote};
use tracing::info;

use super::pad::check_device;
use super::worker::Worker;
use crate::GuestId;
use crate::remote::Command;

impl Worker {
    pub(super) fn apply_pad_mode(&mut self, guest: GuestId) {
        let paused = self.paused;
        let Some(state) = self.guests.get_mut(&guest) else {
            return;
        };
        let permissions = state.permissions;
        let missing = state.pad_problem.is_some();
        let Some(pad) = state.pad.as_mut() else {
            return;
        };
        let check = if !missing && permissions.gamepad_raw {
            check_device(&pad.device, &permissions).map_err(Some)
        } else {
            Err(None)
        };
        let mut error = None;
        let mut lost = None;
        match (check, pad.active) {
            (Ok(()), false) if !paused => match self.sink.connect_raw(pad.slot, &pad.device) {
                Ok(()) => {
                    info!(
                        guest = ?guest,
                        slot = pad.slot,
                        name = %pad.device.name,
                        vendor = format_args!("{:04x}", pad.device.vendor),
                        product = format_args!("{:04x}", pad.device.product),
                        hid = matches!(pad.device.transport, GamepadTransport::Hid { .. }),
                        "guest gamepad created identical to its own"
                    );
                    pad.active = true;
                    pad.note = None;
                }
                Err(err) => {
                    pad.note = Some(refused(&err));
                    error = Some(err);
                }
            },
            (Ok(()), true) if !paused => {}
            (check, active) => {
                if active {
                    if let Err(err) = self.sink.disconnect_raw(pad.slot) {
                        lost = Some(err);
                    }
                    pad.active = false;
                }
                pad.note = check.err().flatten();
                info!(
                    guest = ?guest,
                    slot = pad.slot,
                    name = %pad.device.name,
                    paused,
                    reason = ?pad.note,
                    "guest gamepad converted to Xbox 360"
                );
            }
        }
        let (slot, raw) = (pad.slot, pad.guest_sends_raw());
        state.dirty = true;
        if let Some(err) = error {
            self.warn(&err);
        }
        if let Some(err) = lost {
            match self.sink.assign_gamepad(slot) {
                Ok(()) => self.warn(&err),
                Err(err) => self.pad_failed(guest, slot, &err),
            }
        }
        self.command(Command::GamepadMode { guest, slot, raw });
    }
}

fn refused(err: &InputError) -> PadNote {
    match err {
        InputError::Unsupported(reason) => match PadNote::of(reason) {
            PadNote::Unknown => PadNote::HostCouldNotCreate,
            note => note,
        },
        _ => PadNote::HostCouldNotCreate,
    }
}
