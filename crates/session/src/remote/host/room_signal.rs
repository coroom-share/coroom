use std::sync::Arc;

use coroom_transport::proto::signal::{ErrorCode, SignalMessage};
use tokio::sync::mpsc;
use tracing::debug;

use super::connect::connect_guest;
use super::room::Room;
use crate::remote::RelayProblem;
use crate::remote::SessionWarning;
use crate::remote::{SessionEvent, lock};
use crate::{GuestId, SessionError};

impl Room {
    pub(super) async fn on_signal(&mut self, message: SignalMessage) -> Result<(), SessionError> {
        let core = &self.ctx.core;
        match message {
            SignalMessage::PeerJoined {
                peer_id,
                identity_pk,
                key_package,
                user,
                name,
                avatar,
                device,
            } => {
                let peer = (user, name, avatar, device);
                return self
                    .on_peer_joined(GuestId(peer_id), identity_pk, &key_package, peer)
                    .await;
            }
            SignalMessage::Invited {
                from_user,
                from_name,
                code,
            } => core.emit(SessionEvent::Invited {
                from_user,
                from_name,
                code,
            }),
            SignalMessage::JoinRequested {
                from_user,
                from_name,
            } => core.emit(SessionEvent::JoinRequested {
                from_user,
                from_name,
            }),
            SignalMessage::JoinDeclined {
                from_user,
                from_name,
            } => core.emit(SessionEvent::JoinDeclined {
                from_user,
                from_name,
            }),
            SignalMessage::FriendRequested {
                from_user,
                from_name,
            } => core.emit(SessionEvent::FriendRequested {
                from_user,
                from_name,
            }),
            SignalMessage::Activity { user, activity } => {
                core.emit(SessionEvent::Activity { user, activity });
            }
            SignalMessage::OwnRooms { rooms } => core.emit(SessionEvent::OwnRooms(rooms)),
            SignalMessage::Presence { user, online } => {
                core.emit(SessionEvent::Presence { user, online });
            }
            SignalMessage::Avatar { user, avatar } => {
                let mut changed = false;
                for status in lock(&core.guests).values_mut() {
                    if status.user == user && status.avatar != avatar {
                        status.avatar = avatar;
                        changed = true;
                    }
                }
                if changed {
                    self.ctx.broadcast_members();
                }
                core.emit(SessionEvent::Avatar { user, avatar });
            }
            SignalMessage::QuotaExceeded { message } => self
                .ctx
                .relay_unavailable(RelayProblem::QuotaExceeded(message)),
            SignalMessage::RelayDisabled => self.ctx.relay_unavailable(RelayProblem::Disabled),
            SignalMessage::Candidates {
                from_peer, addrs, ..
            } => self.on_candidates(GuestId(from_peer), addrs),
            SignalMessage::Mls {
                from_peer, payload, ..
            } => self.on_mls(GuestId(from_peer), &payload),
            SignalMessage::PeerLeft { peer_id } => {
                return self.remove(GuestId(peer_id), false).await;
            }
            SignalMessage::Error { code, message } => match code {
                ErrorCode::PeerNotFound => debug!(%message, "peer already out of the room"),
                _ => core.warn_with(SessionWarning::ServerNotice, message),
            },
            other => debug!(?other, "signalling message ignored"),
        }
        Ok(())
    }

    fn on_candidates(&mut self, guest: GuestId, addrs: Vec<std::net::SocketAddr>) {
        let Some(member) = self.members.get(&guest) else {
            return;
        };
        if let Some(extra) = self.connecting.get(&guest) {
            let _ = extra.send(addrs);
            return;
        }
        let (extra_tx, extra_rx) = mpsc::unbounded_channel();
        let key = member.key;
        self.connecting.insert(guest, extra_tx);
        tokio::spawn(connect_guest(
            Arc::clone(&self.ctx),
            guest,
            key,
            addrs,
            extra_rx,
        ));
    }
}
