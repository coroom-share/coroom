use tracing::info;

use coroom_transport::proto::signal::{ErrorCode, HOST_PEER_ID, PeerId, SignalMessage};

use super::state::{FailureKey, HubInner, Left, SessionId};
use super::{Hub, Rejection, Reply, error, poisoned, rejected};

fn not_in_room() -> Rejection {
    rejected(ErrorCode::BadRequest, "you are not in any room")
}

fn peer_not_found(peer: PeerId) -> Rejection {
    rejected(
        ErrorCode::PeerNotFound,
        format!("peer {peer} is not in the room"),
    )
}

impl HubInner {
    fn targets(
        &self,
        session: SessionId,
        to: Option<PeerId>,
    ) -> Result<(PeerId, Vec<SessionId>), Rejection> {
        let (room_id, from) = self
            .sessions
            .get(&session)
            .and_then(|entry| entry.member)
            .ok_or_else(not_in_room)?;
        let room = self
            .rooms
            .get(&room_id)
            .ok_or_else(|| rejected(ErrorCode::RoomClosed, "the room has been closed"))?;
        let member_session = |peer: PeerId| {
            if peer == HOST_PEER_ID {
                Some(room.host.session)
            } else {
                room.guests.get(&peer).map(|member| member.session)
            }
        };
        let sessions = match to {
            Some(peer) if peer == from => {
                return Err(rejected(
                    ErrorCode::BadRequest,
                    "you cannot write to yourself",
                ));
            }
            Some(peer) => vec![member_session(peer).ok_or_else(|| peer_not_found(peer))?],
            None => std::iter::once(HOST_PEER_ID)
                .chain(room.guests.keys().copied())
                .filter(|peer| *peer != from)
                .filter_map(member_session)
                .collect(),
        };
        Ok((from, sessions))
    }
}

impl Hub {
    pub(super) fn forward(&self, session: SessionId, message: SignalMessage) -> Reply {
        let mut inner = self.inner.lock().map_err(|_| poisoned())?;
        let to = match &message {
            SignalMessage::Candidates { to_peer, .. } => Some(*to_peer),
            SignalMessage::Mls { to_peer, .. } => *to_peer,
            _ => {
                return Err(rejected(
                    ErrorCode::BadRequest,
                    "message cannot be forwarded",
                ));
            }
        };
        let (from, sessions) = inner.targets(session, to)?;
        let message = match message {
            SignalMessage::Candidates { to_peer, addrs, .. } => SignalMessage::Candidates {
                from_peer: from,
                to_peer,
                addrs,
            },
            SignalMessage::Mls {
                to_peer, payload, ..
            } => SignalMessage::Mls {
                from_peer: from,
                to_peer,
                payload,
            },
            other => other,
        };
        for target in sessions {
            inner.deliver(target, message.clone());
        }
        Ok(Vec::new())
    }

    pub(super) fn kick(&self, session: SessionId, peer: PeerId) -> (Reply, Option<i64>) {
        let mut kicked = None;
        let reply = self.kick_inner(session, peer, &mut kicked);
        (reply, kicked)
    }

    fn kick_inner(&self, session: SessionId, peer: PeerId, kicked: &mut Option<i64>) -> Reply {
        let mut inner = self.inner.lock().map_err(|_| poisoned())?;
        let (room_id, from) = inner
            .sessions
            .get(&session)
            .and_then(|entry| entry.member)
            .ok_or_else(not_in_room)?;
        if from != HOST_PEER_ID {
            return Err(rejected(ErrorCode::BadRequest, "only the host can kick"));
        }
        let member = inner
            .rooms
            .get_mut(&room_id)
            .and_then(|room| room.guests.remove(&peer))
            .ok_or_else(|| peer_not_found(peer))?;
        *kicked = member.account.user;
        let message = error(ErrorCode::Kicked, "the host has kicked you out of the room");
        inner.deliver(member.session, message);
        if let Some(entry) = inner.sessions.get_mut(&member.session) {
            entry.member = None;
            entry.close();
        }
        drop(inner);
        self.relay.revoke_peer(room_id, peer);
        info!(room = room_id, peer, "guest kicked");
        Ok(vec![SignalMessage::PeerLeft { peer_id: peer }])
    }

    pub(super) fn leave(&self, session: SessionId) -> Left {
        let mut left = Left::default();
        let Ok(mut inner) = self.inner.lock() else {
            return left;
        };
        let Some(entry) = inner.sessions.remove(&session) else {
            return left;
        };
        inner.join_failures.remove(&FailureKey::Session(session));
        if let Some(user) = entry.account.user
            && let Some(set) = inner.online.get_mut(&user)
        {
            set.remove(&session);
            if set.is_empty() {
                inner.online.remove(&user);
                left.last = Some(user);
            }
        }
        let Some((room_id, peer)) = entry.member else {
            return left;
        };
        left.changed.extend(entry.account.user);
        if peer != HOST_PEER_ID {
            let host = inner.rooms.get_mut(&room_id).map(|room| {
                room.guests.remove(&peer);
                room.host.session
            });
            if let Some(host) = host {
                inner.deliver(host, SignalMessage::PeerLeft { peer_id: peer });
            }
            drop(inner);
            self.relay.revoke_peer(room_id, peer);
            info!(room = room_id, peer, "guest left the room");
            return left;
        }
        let Some(room) = inner.rooms.remove(&room_id) else {
            return left;
        };
        inner.codes.remove(&room.code);
        if let Some(user) = room.host.account.user {
            inner.deliver_own_rooms(user);
        }
        for member in room.guests.values() {
            left.changed.extend(member.account.user);
            let message = error(ErrorCode::RoomClosed, "the host has closed the room");
            inner.deliver(member.session, message);
            if let Some(entry) = inner.sessions.get_mut(&member.session) {
                entry.member = None;
            }
        }
        drop(inner);
        self.relay.close_room(room_id);
        info!(room = room_id, "room closed");
        left
    }
}
