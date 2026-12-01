use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use coroom_input::{InputError, InputEvent, InputSink};
use crossbeam_channel::{Receiver, RecvTimeoutError};
use tracing::debug;

use super::state::{GuestState, PacketTiming};
use super::{Job, OUTPUTS_PERIOD, PUBLISH_PERIOD};
use crate::GuestId;
use crate::remote::SessionWarning;
use crate::remote::{Command, Core, lock};

pub(super) struct Worker {
    pub(super) core: Arc<Core>,
    pub(super) sink: Box<dyn InputSink>,
    pub(super) guests: BTreeMap<GuestId, GuestState>,
    pub(super) paused: bool,
    pub(super) user_paused: bool,
    pub(super) sharing: bool,
    pub(super) warned: Vec<String>,
    pub(super) totals: (u64, u64),
    pub(super) last_publish: Instant,
    pub(super) last_outputs: Instant,
    pub(super) run: Vec<InputEvent>,
}

impl Worker {
    pub(super) fn new(core: Arc<Core>, sink: Box<dyn InputSink>) -> Self {
        let now = Instant::now();
        Self {
            core,
            sink,
            guests: BTreeMap::new(),
            paused: false,
            user_paused: false,
            sharing: true,
            warned: Vec::new(),
            totals: (0, 0),
            last_publish: now,
            last_outputs: now,
            run: Vec::with_capacity(64),
        }
    }

    pub(super) fn warn(&mut self, err: &InputError) {
        let text = err.to_string();
        if !self.warned.contains(&text) {
            let warning = match err {
                InputError::PermissionDenied => SessionWarning::InputDenied,
                _ => SessionWarning::InputFailed,
            };
            self.core.warn_with(warning, &text);
            self.warned.push(text);
        }
    }

    pub(super) fn run(mut self, rx: &Receiver<Job>) {
        debug!(backend = self.sink.describe(), "inject thread");
        loop {
            let now = Instant::now();
            let tick = self.sink.tick(now);
            let mut wait = if self.any_pad() {
                OUTPUTS_PERIOD
            } else {
                PUBLISH_PERIOD
            };
            if let Some(tick) = tick {
                wait = wait.min(tick.saturating_duration_since(now));
            }
            match rx.recv_timeout(wait) {
                Ok(job) => {
                    self.handle(job);
                    for job in rx.try_iter().take(256) {
                        self.handle(job);
                    }
                    if self.core.shared.stopping() {
                        break;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.core.shared.stopping() || self.core.ended() {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
            self.housekeeping(Instant::now());
        }
        let guests: Vec<GuestId> = self.guests.keys().copied().collect();
        for guest in guests {
            self.gone(guest);
        }
        self.publish(true);
    }

    pub(super) fn housekeeping(&mut self, now: Instant) {
        self.follow_sharing();
        self.expire_stale(now);
        if self.any_pad() && now.saturating_duration_since(self.last_outputs) >= OUTPUTS_PERIOD {
            self.last_outputs = now;
            self.forward_outputs();
            self.forward_rumble();
        }
        let periodic = now.saturating_duration_since(self.last_publish) >= PUBLISH_PERIOD;
        if periodic {
            self.last_publish = now;
        }
        self.publish(periodic);
    }

    pub(super) fn handle(&mut self, job: Job) {
        self.follow_sharing();
        match job {
            Job::Packet {
                guest,
                seq,
                received,
                queued_us,
                network_us,
                events,
                edge_seq,
                state,
                pads,
            } => {
                let timing = PacketTiming {
                    seq,
                    received,
                    queued_us,
                    network_us,
                };
                if self.packet(guest, timing, events, edge_seq, state) {
                    self.pads(guest, pads);
                }
            }
            Job::Declare { guest, pads } => self.pads(guest, pads),
            Job::Permissions { guest, permissions } => self.permissions(guest, permissions),
            Job::Eis(eis) => self.sink.replace_eis(eis),
            Job::Paused(paused) => {
                self.user_paused = paused;
                self.update_paused();
            }
            Job::VideoPaused { guest, paused } => self.video_paused(guest, paused),
            Job::GuestGone(guest) => self.gone(guest),
        }
    }

    pub(super) fn command(&self, command: Command) {
        if let Some(commands) = lock(&self.core.commands).as_ref() {
            let _ = commands.send(command);
        }
    }
}
