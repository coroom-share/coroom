use coroom_transport::proto::control::PadState as HostPad;

use super::pad::{PadState, guest_reason};
use super::state::{GuestState, PadTold};
use super::worker::Worker;
use crate::latency::InputLatency;
use crate::remote::{Command, lock};

impl Worker {
    pub(super) fn any_pad(&self) -> bool {
        self.guests
            .values()
            .any(|state| state.permissions.gamepad_slot.is_some())
    }

    pub(super) fn forward_outputs(&mut self) {
        for (slot, data) in self.sink.take_outputs() {
            let owner = self.guests.iter().find_map(|(guest, state)| {
                state
                    .pad
                    .as_ref()
                    .filter(|pad| pad.active && pad.slot == slot)
                    .map(|_| *guest)
            });
            if let Some(guest) = owner {
                self.command(Command::GamepadOutput { guest, slot, data });
            }
        }
    }

    pub(super) fn forward_rumble(&mut self) {
        for (slot, rumble) in self.sink.take_rumble() {
            let owner = self.guests.iter().find_map(|(guest, state)| {
                (state.permissions.gamepad_slot == Some(slot)).then_some(*guest)
            });
            if let Some(guest) = owner {
                self.command(Command::GamepadRumble {
                    guest,
                    slot,
                    rumble,
                });
            }
        }
    }

    fn pad_report(state: &GuestState, paused: bool) -> Option<PadTold> {
        let slot = state.permissions.gamepad_slot?;
        let host = match &state.pad_problem {
            Some(reason) => HostPad::Failed(guest_reason(reason)),
            None if paused => HostPad::Paused,
            None => HostPad::Ready,
        };
        let note = state
            .pad
            .as_ref()
            .and_then(|pad| pad.note)
            .map(|note| note.wire().to_owned());
        Some((slot, host, note))
    }

    pub(super) fn publish(&mut self, periodic: bool) {
        let mut updates = Vec::new();
        let mut reports = Vec::new();
        let paused = self.paused;
        for (guest, state) in &mut self.guests {
            if !(state.dirty || (periodic && state.stats_changed)) {
                continue;
            }
            if state.dirty {
                let report = Self::pad_report(state, paused);
                if report != state.told {
                    state.told.clone_from(&report);
                    if let Some((slot, host, note)) = report {
                        reports.push(Command::GamepadStatus {
                            guest: *guest,
                            slot,
                            state: host,
                            note,
                        });
                    }
                }
            }
            state.dirty = false;
            state.stats_changed = false;
            updates.push((
                *guest,
                InputLatency::from_samples(
                    state.latencies.0.iter().copied().collect(),
                    state.applied,
                    state.dropped,
                )
                .with_stages(
                    state.queue.p50(),
                    state.network.p50(),
                    state.inject.p50(),
                    state.repaired,
                ),
                state.pad.as_ref().map(PadState::status),
                state.pad_problem.clone(),
            ));
        }
        for report in reports {
            self.command(report);
        }
        if periodic {
            self.core
                .ledger
                .set_input_counts(self.totals.0, self.totals.1);
        }
        if updates.is_empty() {
            return;
        }
        let mut guests = lock(&self.core.guests);
        for (guest, latency, pad, problem) in updates {
            if let Some(status) = guests.get_mut(&guest) {
                status.input = latency;
                status.gamepad = pad;
                status.gamepad_problem = problem;
            }
        }
    }
}
