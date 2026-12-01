use coroom_input::InputError;
use tracing::info;

use super::worker::Worker;
use crate::remote::SessionWarning;
use crate::{GuestId, Permissions};

impl Worker {
    pub(super) fn permissions(&mut self, guest: GuestId, permissions: Permissions) {
        let state = self.guests.entry(guest).or_default();
        let old = std::mem::replace(&mut state.permissions, permissions);
        state.dirty = true;
        let lost_kbm = old.keyboard_mouse && !permissions.keyboard_mouse;
        let slot_changed = old.gamepad_slot != permissions.gamepad_slot;
        let mut errors = Vec::new();
        if (lost_kbm || (slot_changed && old.gamepad_slot.is_some()))
            && let Err(err) = self.sink.release_all(guest)
        {
            errors.push(err);
        }
        if slot_changed {
            let missing = std::mem::take(&mut state.pad_problem).is_some();
            if let Some(slot) = old.gamepad_slot
                && let Err(err) = self.sink.release_gamepad(slot)
                && !missing
            {
                errors.push(err);
            }
            if let Some(slot) = permissions.gamepad_slot
                && let Err(err) = self.sink.assign_gamepad(slot)
            {
                self.pad_failed(guest, slot, &err);
            }
        }
        if permissions.keyboard_mouse && !old.keyboard_mouse {
            self.sink.prepare();
        }
        for err in errors {
            self.warn(&err);
        }
        if slot_changed {
            if let Some(state) = self.guests.get_mut(&guest) {
                state.pad = None;
                state.told = None;
            }
        } else if old.gamepad_raw != permissions.gamepad_raw
            || old.keyboard_mouse != permissions.keyboard_mouse
        {
            self.apply_pad_mode(guest);
        }
    }

    pub(super) fn pad_failed(&mut self, guest: GuestId, slot: u8, err: &InputError) {
        let reason = err.to_string();
        let Some(state) = self.guests.get_mut(&guest) else {
            return;
        };
        let again = state.pad_problem.as_deref() == Some(reason.as_str());
        state.pad_problem = Some(reason);
        state.dirty = true;
        if again {
            return;
        }
        self.core.warn(SessionWarning::PadNotCreated {
            who: self.core.guest_name(guest),
            slot,
        });
    }

    pub(super) fn retry_pad(&mut self, guest: GuestId) {
        let Some(state) = self.guests.get(&guest) else {
            return;
        };
        let (Some(slot), true) = (state.permissions.gamepad_slot, state.pad_problem.is_some())
        else {
            return;
        };
        match self.sink.assign_gamepad(slot) {
            Ok(()) => {
                info!(guest = ?guest, slot, "the guest's gamepad could now be created");
                if let Some(state) = self.guests.get_mut(&guest) {
                    state.pad_problem = None;
                    state.dirty = true;
                }
            }
            Err(err) => self.pad_failed(guest, slot, &err),
        }
    }

    pub(super) fn gone(&mut self, guest: GuestId) {
        let Some(state) = self.guests.remove(&guest) else {
            return;
        };
        if let Err(err) = self.sink.release_all(guest) {
            self.warn(&err);
        }
        if let Some(slot) = state.permissions.gamepad_slot
            && let Err(err) = self.sink.release_gamepad(slot)
            && state.pad_problem.is_none()
        {
            self.warn(&err);
        }
    }
}
