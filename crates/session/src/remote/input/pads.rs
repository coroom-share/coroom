use coroom_input::InputError;
use coroom_transport::proto::input::{PadData, PadNote};

use super::pad::{PadState, RAW_FAILURES};
use super::worker::Worker;
use crate::GuestId;
use crate::remote::Command;

impl Worker {
    pub(super) fn pads(&mut self, guest: GuestId, pads: Vec<PadData>) {
        for pad in pads {
            let Some(state) = self.guests.get_mut(&guest) else {
                return;
            };
            if state.permissions.gamepad_slot != Some(pad.slot()) {
                state.dropped += 1;
                self.totals.1 += 1;
                continue;
            }
            match pad {
                PadData::Device { slot, device } => {
                    self.retry_pad(guest);
                    let Some(state) = self.guests.get_mut(&guest) else {
                        return;
                    };
                    if let Some(known) = state
                        .pad
                        .as_ref()
                        .filter(|known| known.slot == slot && known.device == device)
                    {
                        let raw = known.guest_sends_raw();
                        state.told = None;
                        state.dirty = true;
                        self.command(Command::GamepadMode { guest, slot, raw });
                        continue;
                    }
                    if state.pad.as_ref().is_some_and(|pad| pad.active)
                        && let Err(err) = self.sink.disconnect_raw(slot)
                    {
                        self.warn(&err);
                    }
                    let Some(state) = self.guests.get_mut(&guest) else {
                        return;
                    };
                    state.pad = Some(PadState::new(slot, device));
                    state.dirty = true;
                    state.told = None;
                    self.apply_pad_mode(guest);
                }
                PadData::Report { slot, data } => {
                    if self.paused
                        || state.video_paused
                        || !state.pad.as_ref().is_some_and(PadState::guest_sends_raw)
                    {
                        state.dropped += 1;
                        self.totals.1 += 1;
                        continue;
                    }
                    state.applied += 1;
                    self.totals.0 += 1;
                    let result = self.sink.raw_report(slot, &data);
                    let failures = state.pad.as_mut().map(|pad| {
                        pad.raw_failures = if result.is_ok() {
                            0
                        } else {
                            pad.raw_failures + 1
                        };
                        pad.raw_failures
                    });
                    if let Err(err) = result {
                        self.warn(&err);
                        if failures.is_some_and(|failures| failures >= RAW_FAILURES) {
                            self.raw_broke(guest, &err);
                        }
                    }
                }
            }
        }
    }

    fn raw_broke(&mut self, guest: GuestId, err: &InputError) {
        let Some(pad) = self
            .guests
            .get_mut(&guest)
            .and_then(|state| state.pad.as_mut())
        else {
            return;
        };
        let slot = pad.slot;
        pad.active = false;
        pad.raw_failures = 0;
        tracing::warn!(slot, error = %err, "the passthrough gamepad stopped accepting its reports");
        pad.note = Some(PadNote::PassthroughStopped);
        if let Err(err) = self.sink.disconnect_raw(slot) {
            self.pad_failed(guest, slot, &err);
        }
        if let Some(state) = self.guests.get_mut(&guest) {
            state.dirty = true;
        }
        self.command(Command::GamepadMode {
            guest,
            slot,
            raw: false,
        });
    }

    pub(super) fn forget_pad(&mut self, guest: GuestId, slot: u8) {
        let Some(state) = self.guests.get_mut(&guest) else {
            return;
        };
        let Some(pad) = state.pad.take_if(|pad| pad.slot == slot) else {
            return;
        };
        state.dirty = true;
        if pad.active
            && let Err(err) = self.sink.disconnect_raw(slot)
        {
            self.warn(&err);
        }
    }
}
