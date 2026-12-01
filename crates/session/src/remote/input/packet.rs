use std::time::Instant;

use coroom_input::{EventClass, InputError, InputEvent};
use coroom_transport::proto::input::{InputState, seq_after};
use tracing::debug;

use super::normalized;
use super::state::PacketTiming;
use super::worker::Worker;
use crate::GuestId;
use crate::remote::lock;

impl Worker {
    pub(super) fn packet(
        &mut self,
        guest: GuestId,
        timing: PacketTiming,
        mut events: Vec<InputEvent>,
        edge_seq: u16,
        state: InputState,
    ) -> bool {
        let PacketTiming {
            seq,
            received,
            queued_us,
            network_us,
        } = timing;
        let entry = self.guests.entry(guest).or_default();
        let paused = self.paused || entry.video_paused;
        entry.stats_changed = true;
        entry.last_packet = Some(received);
        if entry.last_seq.is_some_and(|last| !seq_after(seq, last)) {
            entry.dropped += events.len() as u64;
            self.totals.1 += events.len() as u64;
            return false;
        }
        let gap = entry.stale
            || entry
                .last_seq
                .is_some_and(|last| last.wrapping_add(1) != seq);
        entry.stale = false;
        entry.last_seq = Some(seq);
        let edges = events.iter().filter(|event| !event.is_continuous()).count();
        let (mut repeated, lost) = entry.edges.accept(edge_seq, edges);
        if lost > 0 {
            debug!(
                ?guest,
                lost, "guest events lost past their repeats: repaired from the state"
            );
        }
        if repeated > 0 {
            events.retain(|event| {
                let skip = repeated > 0 && !event.is_continuous();
                repeated -= usize::from(skip);
                !skip
            });
        }
        if paused {
            entry.dropped += events.len() as u64;
            self.totals.1 += events.len() as u64;
            entry.view = state;
            return false;
        }
        if gap {
            entry.repaired += 1;
            for event in &events {
                entry.view.apply(event);
            }
            events.extend(entry.view.diff(&state));
        }
        let permissions = entry.permissions;
        let mut errors = Vec::new();
        let (mut applied, mut dropped) = (0u64, 0u64);
        let mut run = std::mem::take(&mut self.run);
        run.clear();
        let mut run_class: Option<EventClass> = None;
        for event in &events {
            let class = event.class();
            let allowed = match class {
                EventClass::KeyboardMouse => permissions.keyboard_mouse,
                EventClass::Gamepad(slot) => permissions.gamepad_slot == Some(slot),
                EventClass::Control => true,
            };
            if !allowed {
                dropped += 1;
                continue;
            }
            match event {
                InputEvent::ReleaseAll => {
                    self.flush_run(guest, &mut run, &mut errors, &mut applied, &mut dropped);
                    match self.sink.release_all(guest) {
                        Ok(()) => applied += 1,
                        Err(err) => {
                            dropped += 1;
                            errors.push(err);
                        }
                    }
                    continue;
                }
                InputEvent::GamepadDisconnected { slot } => {
                    self.flush_run(guest, &mut run, &mut errors, &mut applied, &mut dropped);
                    self.forget_pad(guest, *slot);
                }
                _ => {}
            }
            if run_class != Some(class) {
                self.flush_run(guest, &mut run, &mut errors, &mut applied, &mut dropped);
                run_class = Some(class);
            }
            run.push(*event);
        }
        self.flush_run(guest, &mut run, &mut errors, &mut applied, &mut dropped);
        self.run = run;
        let injected = Instant::now();
        if let Some(entry) = self.guests.get_mut(&guest) {
            entry.view = state;
            entry.applied += applied;
            entry.dropped += dropped;
            if !events.is_empty() {
                let inject_us = injected.saturating_duration_since(received).as_micros() as u64;
                entry.inject.push(inject_us);
                entry.queue.push(u64::from(queued_us));
                if let Some(network_us) = network_us {
                    entry.network.push(network_us);
                    let total = network_us + inject_us;
                    entry.latencies.push(total);
                    self.core.ledger.record_input_latency(
                        total,
                        u64::from(queued_us),
                        network_us,
                        inject_us,
                    );
                }
            }
        }
        self.totals.0 += applied;
        self.totals.1 += dropped;
        for err in errors {
            self.warn(&err);
        }
        true
    }

    fn flush_run(
        &mut self,
        guest: GuestId,
        run: &mut Vec<InputEvent>,
        errors: &mut Vec<InputError>,
        applied: &mut u64,
        dropped: &mut u64,
    ) {
        if run.is_empty() {
            return;
        }
        let cursor = *lock(&self.core.shared.cursor);
        let size = self.core.shared.captured_size();
        self.sink
            .host_cursor(cursor.zip(size).map(|(cursor, (width, height))| {
                (normalized(cursor.x, width), normalized(cursor.y, height))
            }));
        let done = self.sink.inject_batch(run, guest, errors);
        *applied += done as u64;
        *dropped += (run.len() - done) as u64;
        run.clear();
    }
}
