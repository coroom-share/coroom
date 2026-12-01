use std::time::Instant;

use coroom_transport::proto::input::STALE_AFTER;
use tracing::debug;

use super::worker::Worker;
use crate::GuestId;

impl Worker {
    pub(super) fn expire_stale(&mut self, now: Instant) {
        if self.paused {
            return;
        }
        let mut errors = Vec::new();
        for (guest, state) in &mut self.guests {
            let Some(last) = state.last_packet else {
                continue;
            };
            if state.stale
                || state.video_paused
                || !state.view.any_pressed()
                || now.saturating_duration_since(last) < STALE_AFTER
            {
                continue;
            }
            debug!(
                guest = guest.0,
                "no input from the guest in {STALE_AFTER:?}: releasing what it holds"
            );
            state.stale = true;
            state.view.release_all();
            state.stats_changed = true;
            if let Err(err) = self.sink.release_all(*guest) {
                errors.push(err);
            }
        }
        for err in errors {
            self.warn(&err);
        }
    }

    pub(super) fn follow_sharing(&mut self) {
        let sharing = self.core.shared.sharing();
        if sharing != self.sharing {
            self.sharing = sharing;
            debug!(sharing, "guest input follows what is shared");
            self.update_paused();
        }
    }

    pub(super) fn update_paused(&mut self) {
        let paused = self.user_paused || !self.sharing;
        if paused == self.paused {
            return;
        }
        self.paused = paused;
        let guests: Vec<GuestId> = self.guests.keys().copied().collect();
        if paused {
            for guest in &guests {
                if let Err(err) = self.sink.release_all(*guest) {
                    self.warn(&err);
                }
            }
        }
        for guest in guests {
            self.apply_pad_mode(guest);
        }
        for state in self.guests.values_mut() {
            state.dirty = true;
        }
    }

    pub(super) fn video_paused(&mut self, guest: GuestId, paused: bool) {
        let state = self.guests.entry(guest).or_default();
        if state.video_paused == paused {
            return;
        }
        state.video_paused = paused;
        state.dirty = true;
        debug!(guest = guest.0, paused, "guest input follows its video");
        if paused && let Err(err) = self.sink.release_all(guest) {
            self.warn(&err);
        }
    }
}
