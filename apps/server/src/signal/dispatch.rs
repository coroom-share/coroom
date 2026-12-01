use coroom_transport::proto::signal::{ErrorCode, SignalMessage};

use super::state::SessionId;
use super::{Hub, Reply, rejected};

impl Hub {
    pub(super) async fn handle(&self, session: SessionId, message: SignalMessage) -> Reply {
        match message {
            SignalMessage::CreateRoom { identity_pk, name } => {
                let reply = self.create_room(session, identity_pk, &name).await;
                if reply.is_ok() {
                    self.announce_session_activity(session).await;
                }
                reply
            }
            SignalMessage::JoinRoom {
                code,
                identity_pk,
                key_package,
            } => {
                let reply = self.join_room(session, &code, identity_pk, key_package);
                if reply.is_ok() {
                    self.announce_session_activity(session).await;
                }
                reply
            }
            message @ (SignalMessage::Candidates { .. } | SignalMessage::Mls { .. }) => {
                self.forward(session, message)
            }
            SignalMessage::Kick { peer_id } => {
                let (reply, kicked) = self.kick(session, peer_id);
                if let Some(user) = kicked {
                    self.announce_activity(user).await;
                }
                reply
            }
            SignalMessage::Invite { to_user, code } => self.invite(session, to_user, &code).await,
            SignalMessage::JoinRequest { to_user } => self.join_request(session, to_user).await,
            SignalMessage::JoinDecline { to_user } => self.join_decline(session, to_user),
            SignalMessage::Auth { .. } => Err(rejected(
                ErrorCode::BadRequest,
                "you are already authenticated",
            )),
            _ => Err(rejected(
                ErrorCode::BadRequest,
                "message not valid for the server",
            )),
        }
    }
}
