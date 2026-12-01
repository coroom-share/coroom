use std::collections::BTreeMap;

use tracing::{info, warn};

use coroom_transport::proto::control::Role;
use coroom_transport::proto::signal::{ErrorCode, HOST_PEER_ID, SignalMessage};

use super::state::{Account, Member, RelayState, Room, SessionId};
use super::{Hub, MAX_ROOM_NAME, QUOTA_MESSAGE, Rejection, Reply, poisoned, random_code, rejected};
use crate::relay::Grant;

impl Hub {
    pub(super) fn relay_message(
        &self,
        state: RelayState,
        grant: Grant,
    ) -> Result<SignalMessage, Rejection> {
        match state {
            RelayState::Available => {
                let token = self.relay.grant(grant).ok_or_else(|| {
                    rejected(ErrorCode::Internal, "could not generate the relay token")
                })?;
                Ok(SignalMessage::RelayToken {
                    token: token.to_vec(),
                    max_kbps: self.relay.max_kbps(),
                })
            }
            RelayState::Disabled => Ok(SignalMessage::RelayDisabled),
            RelayState::Quota => Ok(SignalMessage::QuotaExceeded {
                message: QUOTA_MESSAGE.to_owned(),
            }),
        }
    }

    pub(super) fn check_identity(
        account: &Account,
        identity_pk: &[u8; 32],
    ) -> Result<(), Rejection> {
        match account.device_pk {
            Some(device) if device != *identity_pk => Err(rejected(
                ErrorCode::BadRequest,
                "the identity is not the one of the device you signed in with",
            )),
            _ => Ok(()),
        }
    }

    async fn room_relay(&self, user: Option<i64>) -> RelayState {
        if !self.config.relay_enabled {
            return RelayState::Disabled;
        }
        let (Some(quota), Some(user)) = (&self.quota, user) else {
            return RelayState::Available;
        };
        if let Err(err) = quota.load(user).await {
            warn!(error = %err, "could not read the relay usage");
        }
        if quota.exceeded(user) {
            RelayState::Quota
        } else {
            RelayState::Available
        }
    }

    pub(super) async fn create_room(
        &self,
        session: SessionId,
        identity_pk: [u8; 32],
        name: &str,
    ) -> Reply {
        if name.chars().count() > MAX_ROOM_NAME {
            return Err(rejected(
                ErrorCode::BadRequest,
                format!("the room name cannot exceed {MAX_ROOM_NAME} characters"),
            ));
        }
        let account = self.session_account(session)?;
        Self::check_identity(&account, &identity_pk)?;
        let relay = self.room_relay(account.user).await;
        let mut inner = self.inner.lock().map_err(|_| poisoned())?;
        if inner
            .sessions
            .get(&session)
            .is_some_and(|entry| entry.member.is_some())
        {
            return Err(rejected(ErrorCode::BadRequest, "you are already in a room"));
        }
        let code = loop {
            let code = random_code()
                .ok_or_else(|| rejected(ErrorCode::Internal, "could not generate the room code"))?;
            if !inner.codes.contains_key(&code) {
                break code;
            }
        };
        let room_id = inner.next_room;
        inner.next_room += 1;
        inner.codes.insert(code.clone(), room_id);
        let host_user = account.user;
        let host = Member {
            session,
            identity_pk,
            account,
        };
        let room = Room {
            code: code.clone(),
            host,
            guests: BTreeMap::new(),
            next_peer: HOST_PEER_ID + 1,
            relay,
        };
        inner.rooms.insert(room_id, room);
        if let Some(entry) = inner.sessions.get_mut(&session) {
            entry.member = Some((room_id, HOST_PEER_ID));
        }
        if let Some(user) = host_user {
            inner.deliver_own_rooms(user);
        }
        drop(inner);
        info!(room = room_id, relay = ?relay, "room created");
        let grant = Grant {
            room: room_id,
            peer: HOST_PEER_ID,
            role: Role::Host,
            identity_pk,
            host_user,
        };
        let relay_message = self.relay_message(relay, grant)?;
        Ok(vec![SignalMessage::RoomCreated { code }, relay_message])
    }
}
