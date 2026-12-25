mod connect;
mod mls;

use std::net::SocketAddr;
use std::sync::Arc;

use coroom_transport::connect::RelayInfo;
use coroom_transport::crypto::{KeyPackageBundle, RoomGroup};
use coroom_transport::proto::signal::{ErrorCode, HOST_PEER_ID, SignalMessage};
use coroom_transport::relay::RelayBinding;
use coroom_transport::signal::SignalSender;
use coroom_transport::{Endpoint, PublicKey};
use tokio::sync::mpsc;
use tracing::debug;

use super::super::{Core, RemoteConfig, SessionEvent, lock};
use super::FrameQueue;
use crate::SessionError;
use crate::loopback::DecodeControl;
use crate::remote::RelayProblem;
use crate::remote::SessionWarning;

pub(super) struct Room {
    pub(super) core: Arc<Core>,
    pub(super) config: RemoteConfig,
    pub(super) code: String,
    pub(super) endpoint: Endpoint,
    pub(super) signal: SignalSender,
    pub(super) server: SocketAddr,
    pub(super) host_pk: PublicKey,
    pub(super) bundle: Option<KeyPackageBundle>,
    pub(super) group: Option<RoomGroup>,
    pub(super) relay: Option<RelayBinding>,
    pub(super) relay_known: bool,
    pub(super) candidates: Option<Vec<SocketAddr>>,
    pub(super) connection: Option<tokio::task::JoinHandle<()>>,
    pub(super) extra_candidates: Option<mpsc::UnboundedSender<Vec<SocketAddr>>>,
    pub(super) frames: FrameQueue,
    pub(super) decode: Arc<DecodeControl>,
    pub(super) disconnected: mpsc::UnboundedSender<Result<(), SessionError>>,
}

impl Room {
    pub(super) async fn on_signal(&mut self, message: SignalMessage) -> Result<(), SessionError> {
        let event = match message {
            SignalMessage::Mls {
                from_peer: HOST_PEER_ID,
                payload,
                ..
            } => return self.on_mls(&payload).await,
            SignalMessage::Candidates {
                from_peer: HOST_PEER_ID,
                addrs,
                ..
            } => {
                if self.connection.is_some()
                    && let Some(extra) = &self.extra_candidates
                {
                    let _ = extra.send(addrs.clone());
                }
                self.candidates = Some(addrs);
                self.maybe_connect();
                return Ok(());
            }
            SignalMessage::RelayToken { token, max_kbps } => {
                lock(&self.core.link).relay_max_kbps = max_kbps;
                let info = RelayInfo {
                    addr: self.server,
                    token,
                    max_kbps,
                };
                match self.endpoint.bind_relay(info.params()).await {
                    Ok(binding) => {
                        self.relay = Some(binding);
                        self.relay_known = true;
                        self.maybe_connect();
                    }
                    Err(err) => self.no_relay(RelayProblem::Unusable(err.to_string())),
                }
                return Ok(());
            }
            SignalMessage::QuotaExceeded { message } => {
                self.no_relay(RelayProblem::QuotaExceeded(message));
                return Ok(());
            }
            SignalMessage::RelayDisabled => {
                self.no_relay(RelayProblem::Disabled);
                return Ok(());
            }
            SignalMessage::Invited {
                from_user,
                from_name,
                code,
            } => SessionEvent::Invited {
                from_user,
                from_name,
                code,
            },
            SignalMessage::JoinRequested {
                from_user,
                from_name,
            } => SessionEvent::JoinRequested {
                from_user,
                from_name,
            },
            SignalMessage::JoinDeclined {
                from_user,
                from_name,
            } => SessionEvent::JoinDeclined {
                from_user,
                from_name,
            },
            SignalMessage::FriendRequested {
                from_user,
                from_name,
            } => SessionEvent::FriendRequested {
                from_user,
                from_name,
            },
            SignalMessage::Activity { user, activity } => SessionEvent::Activity { user, activity },
            SignalMessage::OwnRooms { rooms } => SessionEvent::OwnRooms(rooms),
            SignalMessage::Presence { user, online } => SessionEvent::Presence { user, online },
            SignalMessage::Avatar { user, avatar } => {
                let mut link = lock(&self.core.link);
                if link.host_user == user {
                    link.host_avatar = avatar;
                }
                SessionEvent::Avatar { user, avatar }
            }
            SignalMessage::Error { code, message } => match code {
                ErrorCode::Kicked => return Err(SessionError::Removed),
                ErrorCode::RoomClosed => return Err(SessionError::RoomClosed),
                _ => {
                    self.core.warn_with(SessionWarning::ServerNotice, message);
                    return Ok(());
                }
            },
            other => {
                debug!(?other, "signaling message ignored");
                return Ok(());
            }
        };
        self.core.emit(event);
        Ok(())
    }
}
