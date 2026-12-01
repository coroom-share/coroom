use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use coroom_transport::PublicKey;
use coroom_transport::crypto::RoomGroup;
use coroom_transport::crypto::hpke::{self, PairwiseOffer};
use coroom_transport::nat::MappingReport;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::signal::SignalMessage;
use tokio::sync::mpsc;
use tracing::debug;

use super::ctx::HostCtx;
use super::send;
use crate::remote::SessionWarning;
use crate::remote::wire::{Payload, pairwise_info, require_pq_offer};
use crate::remote::{SessionEvent, advertised_candidates, lock};
use crate::{GuestId, SessionError};

pub(super) struct Member {
    pub(super) key: PublicKey,
    pub(super) leaf: u32,
}

pub(super) struct Room {
    pub(super) ctx: Arc<HostCtx>,
    pub(super) group: RoomGroup,
    pub(super) code: String,
    pub(super) candidates: Vec<std::net::SocketAddr>,
    pub(super) members: BTreeMap<GuestId, Member>,
    pub(super) connecting: BTreeMap<GuestId, mpsc::UnboundedSender<Vec<std::net::SocketAddr>>>,
    pub(super) moved: Option<crossbeam_channel::Sender<()>>,
}

impl Room {
    pub(super) async fn mls(&self, to: GuestId, payload: Vec<u8>) -> Result<(), SessionError> {
        let message = SignalMessage::Mls {
            from_peer: 0,
            to_peer: Some(to.0),
            payload,
        };
        send(&self.ctx.signal, message).await
    }

    pub(super) async fn send_candidates(&self, guest: GuestId) -> Result<(), SessionError> {
        let message = SignalMessage::Candidates {
            from_peer: 0,
            to_peer: guest.0,
            addrs: self.candidates.clone(),
        };
        send(&self.ctx.signal, message).await
    }

    pub(super) async fn announce_mapping(
        &mut self,
        report: &MappingReport,
        observed: std::net::SocketAddr,
    ) -> Result<(), SessionError> {
        let with_wan =
            advertised_candidates(&self.ctx.config, &self.ctx.endpoint, observed, Some(report));
        if with_wan == self.candidates {
            return Ok(());
        }
        self.candidates = with_wan;
        let members: Vec<GuestId> = self.members.keys().copied().collect();
        for guest in members {
            self.send_candidates(guest).await?;
        }
        Ok(())
    }

    pub(super) fn on_mls(&mut self, guest: GuestId, payload: &[u8]) {
        let Some(member) = self.members.get(&guest) else {
            return;
        };
        let Some(Payload::PairwiseOffer(offer)) = Payload::decode(payload) else {
            debug!(guest = guest.0, "MLS message from a guest ignored");
            return;
        };
        let accepted = PairwiseOffer::from_bytes(offer).and_then(|offer| {
            require_pq_offer(&offer)?;
            hpke::accept_pairwise_secret(
                &self.ctx.core.identity,
                &member.key,
                &offer,
                &pairwise_info(&self.code),
            )
        });
        let core = &self.ctx.core;
        match accepted {
            Ok(secret) => {
                if let Err(err) = self.ctx.input.add_guest(guest, &secret) {
                    core.warn_with(
                        SessionWarning::GuestInputDisabled {
                            who: core.guest_name(guest),
                        },
                        format_args!("could not prepare the input key: {err}"),
                    );
                }
                lock(&core.input_keys).insert(guest.0, secret);
                if let Some(status) = lock(&core.guests).get_mut(&guest) {
                    status.input_key = true;
                }
                core.emit(SessionEvent::InputKeyReady { peer: guest.0 });
            }
            Err(err) => core.warn_with(
                SessionWarning::GuestInputDisabled {
                    who: core.guest_name(guest),
                },
                format_args!("the input key offer is not valid: {err}"),
            ),
        }
    }

    pub(super) fn install_chat_key(&self, forget_older: bool) {
        let installed = self
            .group
            .chat_key()
            .map_err(|err| err.to_string())
            .and_then(|key| lock(&self.ctx.core.chat).install(key, forget_older));
        if let Err(err) = installed {
            self.ctx.core.warn_with(
                SessionWarning::Encryption,
                format_args!("could not prepare the chat key: {err}"),
            );
        }
    }

    pub(super) fn move_all(
        &mut self,
        message: ControlMessage,
        done: crossbeam_channel::Sender<()>,
    ) {
        *lock(&self.ctx.moving) = Some(message.clone());
        self.ctx.broadcast(&message);
        self.moved = Some(done);
        self.check_moved();
    }

    pub(super) fn check_moved(&mut self) {
        if self.members.is_empty()
            && let Some(done) = self.moved.take()
        {
            let _ = done.try_send(());
        }
    }

    pub(super) async fn shutdown(&self) {
        for control in lock(&self.ctx.links).controls() {
            let _ = control.send(&ControlMessage::Bye);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.ctx.endpoint.close();
    }
}
