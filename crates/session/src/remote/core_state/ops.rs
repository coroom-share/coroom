use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_transport::crypto::sframe::MediaKey;
use tracing::debug;

use super::{Core, lock};
use crate::latency::LinkSummary;
use crate::remote::{SessionEvent, SessionWarning, Trouble};
use crate::{GuestId, SessionError, SessionState};

impl Core {
    pub(crate) fn clock_us(&self, at: Instant) -> u64 {
        at.saturating_duration_since(self.clock_origin).as_micros() as u64
    }

    pub(crate) fn emit(&self, event: SessionEvent) {
        debug!(%event, "session event");
        if let SessionEvent::RelayUnavailable(problem) = &event {
            tracing::warn!(%problem, "the room has no relay");
        }
        let _ = self.events.send(event);
    }

    pub(crate) fn warn(&self, warning: SessionWarning) {
        tracing::warn!(%warning, "session warning");
        self.emit(SessionEvent::Warning(warning));
    }

    pub(crate) fn warn_with(&self, warning: SessionWarning, detail: impl std::fmt::Display) {
        tracing::warn!(%warning, %detail, "session warning");
        self.emit(SessionEvent::Warning(warning));
    }

    pub(crate) fn trouble(&self, trouble: Trouble, active: bool) {
        self.emit(SessionEvent::Trouble { trouble, active });
    }

    pub(crate) fn guest_name(&self, guest: GuestId) -> String {
        lock(&self.guests)
            .get(&guest)
            .map(|status| status.name.clone())
            .unwrap_or_default()
    }

    pub(crate) fn state(&self) -> SessionState {
        *lock(&self.state)
    }

    pub(crate) fn set_state(&self, to: SessionState) {
        let mut state = lock(&self.state);
        if state.can_transition_to(to) {
            *state = to;
        }
    }

    pub(in crate::remote) fn transition(&self, to: SessionState) -> Result<(), SessionError> {
        let mut state = lock(&self.state);
        if !state.can_transition_to(to) {
            return Err(SessionError::InvalidTransition { from: *state, to });
        }
        *state = to;
        Ok(())
    }

    pub(crate) fn end(&self, reason: Option<SessionError>) {
        {
            let mut end = lock(&self.end);
            if end.done {
                return;
            }
            end.done = true;
            end.reason = reason.clone();
        }
        *lock(&self.state) = SessionState::Closed;
        self.emit(SessionEvent::Ended(reason));
        self.shared.finish(None);
        self.guest_input.stop();
        lock(&self.audio_tx).take();
        lock(&self.port_mapping).take();
    }

    pub(crate) fn ended(&self) -> bool {
        lock(&self.end).done
    }

    pub(in crate::remote) fn end_reason(&self) -> Option<SessionError> {
        lock(&self.end).reason.clone()
    }

    pub(crate) fn install_epoch(&self, epoch: u64, keys: &[(u32, MediaKey)]) -> bool {
        if self
            .ring
            .epochs()
            .last()
            .is_some_and(|newest| *newest >= epoch)
        {
            return false;
        }
        match self.ring.install_epoch(epoch, keys) {
            Ok(()) => {
                self.epoch.store(epoch, Ordering::Release);
                self.emit(SessionEvent::EpochChanged { epoch });
                true
            }
            Err(err) => {
                self.warn_with(
                    SessionWarning::Encryption,
                    format_args!("could not install the keys of epoch {epoch}: {err}"),
                );
                false
            }
        }
    }

    pub(crate) fn link_summary(&self) -> Option<LinkSummary> {
        let link = lock(&self.link);
        let safety = link.safety_number?;
        let (rtt_ms, stats) = match (&link.connection, &link.receiver) {
            (Some(conn), Some(receiver)) => {
                (conn.rtt().as_secs_f64() * 1000.0, Some(receiver.stats()))
            }
            _ => (0.0, None),
        };
        let stats = stats.unwrap_or_default();
        let total = stats.lost_objects + stats.received_objects;
        Some(LinkSummary {
            path: link
                .path
                .map_or_else(|| "not connected".to_owned(), |path| path.to_string()),
            remote: link
                .connection
                .as_ref()
                .map(|conn| conn.remote_address().to_string()),
            rtt_ms,
            target_kbps: link.target_kbps,
            loss_percent: if total == 0 {
                0.0
            } else {
                stats.lost_objects as f64 * 100.0 / total as f64
            },
            groups_dropped: stats.dropped,
            groups_recovered: stats.recovered_fec + stats.recovered_nack,
            epoch: self.epoch.load(Ordering::Acquire),
            safety_number: safety.to_string(),
            peer_fingerprint: link.host_fingerprint.clone(),
            peer_name: link.host_name.clone(),
            sframe: self.sframe,
        })
    }
}
