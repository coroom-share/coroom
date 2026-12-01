use std::time::Instant;

use tracing::{info, warn};

use coroom_transport::proto::control::Role;
use coroom_transport::proto::signal::{ErrorCode, SignalMessage, is_valid_room_code};

use super::state::{FailureKey, Member, SessionId};
use super::{Hub, MAX_JOIN_FAILURES, Reply, no_room, poisoned, rejected};
use crate::relay::Grant;

impl Hub {
    pub(super) fn join_room(
        &self,
        session: SessionId,
        code: &str,
        identity_pk: [u8; 32],
        key_package: Vec<u8>,
    ) -> Reply {
        let code = code.trim().to_ascii_uppercase();
        if !is_valid_room_code(&code) {
            return Err(rejected(ErrorCode::RoomNotFound, "invalid room code"));
        }
        let mut inner = self.inner.lock().map_err(|_| poisoned())?;
        let Some(entry) = inner.sessions.get(&session) else {
            return Err(rejected(ErrorCode::Internal, "unknown session"));
        };
        let account = entry.account.clone();
        Self::check_identity(&account, &identity_pk)?;
        if entry.member.is_some() {
            return Err(rejected(ErrorCode::BadRequest, "you are already in a room"));
        }
        let failure_key = match account.user {
            Some(user) => FailureKey::User(user),
            None => FailureKey::Session(session),
        };
        let now = Instant::now();
        if inner.recent_failures(failure_key, now) >= MAX_JOIN_FAILURES {
            warn!(session, "too many room codes that do not exist");
            return Err(rejected(
                ErrorCode::RoomNotFound,
                "too many room codes that do not exist; wait a minute and check the code with \
                 the host",
            ));
        }
        let Some(&room_id) = inner.codes.get(&code) else {
            inner.note_failure(failure_key, now);
            return Err(no_room(&code));
        };
        let max_guests = self.config.max_guests as usize;
        let Some(room) = inner.rooms.get_mut(&room_id) else {
            return Err(no_room(&code));
        };
        if room.guests.len() >= max_guests {
            return Err(rejected(
                ErrorCode::RoomFull,
                format!("the room already has {max_guests} guests"),
            ));
        }
        let peer_id = room.next_peer;
        room.next_peer += 1;
        let repeated = account.user.is_some()
            && room
                .members()
                .any(|member| member.account.user == account.user);
        let peer_joined = SignalMessage::PeerJoined {
            peer_id,
            identity_pk,
            key_package,
            user: account.user_id(),
            name: account.name.clone(),
            avatar: account.avatar,
            device: repeated.then(|| account.device.clone()),
        };
        room.guests.insert(
            peer_id,
            Member {
                session,
                identity_pk,
                account,
            },
        );
        let host = &room.host;
        let host_session = host.session;
        let host_user = host.account.user;
        let joined = SignalMessage::Joined {
            room_id,
            host_pk: host.identity_pk,
            your_peer_id: peer_id,
            host_user: host.account.user_id(),
            host_name: host.account.name.clone(),
            host_avatar: host.account.avatar,
        };
        let relay = room.relay;
        if let Some(entry) = inner.sessions.get_mut(&session) {
            entry.member = Some((room_id, peer_id));
        }
        inner.deliver(host_session, peer_joined);
        drop(inner);
        info!(room = room_id, peer = peer_id, "guest in the room");
        let grant = Grant {
            room: room_id,
            peer: peer_id,
            role: Role::Guest,
            identity_pk,
            host_user,
        };
        let relay_message = self.relay_message(relay, grant)?;
        Ok(vec![joined, relay_message])
    }
}
