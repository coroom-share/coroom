use tracing::warn;

use coroom_transport::proto::signal::SignalMessage;

use super::state::{HubInner, SessionId};

impl HubInner {
    pub(super) fn deliver(&mut self, session: SessionId, message: SignalMessage) {
        let Some(entry) = self.sessions.get_mut(&session) else {
            return;
        };
        if entry.tx.try_send(message).is_err() {
            warn!(session, "signalling session saturated; closing it");
            entry.close();
        }
    }

    pub(super) fn deliver_user(&mut self, user: i64, message: &SignalMessage) -> usize {
        let sessions = self.sessions_of(user);
        for session in &sessions {
            self.deliver(*session, message.clone());
        }
        sessions.len()
    }

    pub(super) fn deliver_own_rooms(&mut self, user: i64) {
        for session in self.sessions_of(user) {
            let rooms = self.own_rooms(user, session);
            self.deliver(session, SignalMessage::OwnRooms { rooms });
        }
    }
}
