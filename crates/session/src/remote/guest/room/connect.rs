use std::sync::Arc;

use coroom_transport::connect::virtual_addr;
use coroom_transport::proto::signal::HOST_PEER_ID;
use tokio::sync::mpsc;

use super::super::super::SessionEvent;
use super::super::receive::{Dial, receive};
use super::Room;

impl Room {
    pub(super) fn no_relay(&mut self, problem: crate::remote::RelayProblem) {
        self.relay = None;
        self.relay_known = true;
        self.core.emit(SessionEvent::RelayUnavailable(problem));
        self.maybe_connect();
    }

    pub(super) fn maybe_connect(&mut self) {
        if self.connection.is_some() || !self.relay_known {
            return;
        }
        let Some(candidates) = &self.candidates else {
            return;
        };
        let relay = self.relay.as_ref().map(|_| virtual_addr(HOST_PEER_ID));
        let dial = Dial {
            host_pk: self.host_pk,
            candidates: candidates.clone(),
            relay,
            force_relay: relay.is_some() && (self.config.force_relay || candidates.is_empty()),
            punch_timeout: self.config.punch_timeout,
            probe: self.config.quality_probe,
        };
        let (extra_tx, extra_rx) = mpsc::unbounded_channel();
        let (core, endpoint, frames, decode, done) = (
            Arc::clone(&self.core),
            self.endpoint.clone(),
            self.frames.clone(),
            Arc::clone(&self.decode),
            self.disconnected.clone(),
        );
        self.connection = Some(tokio::spawn(async move {
            let result = receive(&core, endpoint, dial, &frames, decode, extra_rx).await;
            let _ = done.send(result);
        }));
        self.extra_candidates = Some(extra_tx);
    }
}
