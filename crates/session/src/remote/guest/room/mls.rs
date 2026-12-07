use std::sync::atomic::Ordering;

use coroom_transport::crypto::{Processed, RoomGroup, hpke};
use coroom_transport::proto::signal::{HOST_PEER_ID, SignalMessage};
use tracing::debug;

use super::super::super::chat::install_guest_key;
use super::super::super::wire::{Payload, host_recipient, pairwise_info};
use super::super::super::{Core, SessionEvent, lock};
use super::Room;
use crate::SessionError;
use crate::remote::SessionWarning;

fn install_chat_key(core: &Core, group: &RoomGroup, forget_older: bool) {
    match group.chat_key() {
        Ok(key) => install_guest_key(core, key, forget_older),
        Err(err) => core.warn_with(
            SessionWarning::Encryption,
            format_args!("could not prepare the chat key: {err}"),
        ),
    }
}

fn crypto(err: impl std::fmt::Display) -> SessionError {
    SessionError::Crypto(err.to_string())
}

impl Room {
    pub(super) async fn on_mls(&mut self, payload: &[u8]) -> Result<(), SessionError> {
        match Payload::decode(payload) {
            Some(Payload::Welcome(welcome)) => {
                let Some(bundle) = self.bundle.take() else {
                    debug!("repeated Welcome; ignored");
                    return Ok(());
                };
                let group = RoomGroup::join(welcome, bundle)
                    .map_err(|err| crypto(format!("could not join the group: {err}")))?;
                let host_leaf = group.host_leaf_index();
                let host_key = group
                    .members()
                    .into_iter()
                    .find(|member| member.leaf_index == host_leaf)
                    .map(|member| member.public_key);
                if host_key != Some(self.host_pk) {
                    return Err(crypto(
                        "the MLS group was not created by the host's identity",
                    ));
                }
                self.core
                    .ring
                    .set_own_leaf(group.own_leaf_index())
                    .map_err(crypto)?;
                self.core.host_leaf.store(host_leaf, Ordering::Release);
                self.core
                    .install_epoch(group.epoch(), &group.media_keys().map_err(crypto)?);
                install_chat_key(&self.core, &group, true);
                self.group = Some(group);
                Ok(())
            }
            Some(Payload::Commit(commit)) => {
                let Some(group) = &mut self.group else {
                    debug!("commit before the Welcome; ignored");
                    return Ok(());
                };
                match group.process(commit) {
                    Ok(Processed::Commit { epoch, removed, .. }) => {
                        let keys = group.media_keys().map_err(crypto)?;
                        self.core.install_epoch(epoch, &keys);
                        install_chat_key(&self.core, group, !removed.is_empty());
                        Ok(())
                    }
                    Ok(Processed::Removed { .. }) => {
                        self.core.removed.store(true, Ordering::Release);
                        Err(SessionError::Removed)
                    }
                    Ok(_) => Ok(()),
                    Err(err) => {
                        self.core.warn_with(
                            SessionWarning::Encryption,
                            format_args!("MLS commit from the host rejected: {err}"),
                        );
                        Ok(())
                    }
                }
            }
            Some(Payload::HostPqKey(key)) => {
                self.start_pairwise(key).await;
                Ok(())
            }
            _ => {
                debug!("unknown MLS message; ignored");
                Ok(())
            }
        }
    }

    async fn start_pairwise(&mut self, signed_key: &[u8]) {
        let recipient = match host_recipient(self.host_pk, signed_key) {
            Ok(recipient) => recipient,
            Err(err) => {
                self.core.warn_with(SessionWarning::HostKeyUnverified, err);
                return;
            }
        };
        match hpke::derive_pairwise_secret(
            &self.core.identity,
            &recipient,
            &pairwise_info(&self.code),
        ) {
            Ok((offer, secret)) => {
                let payload = Payload::PairwiseOffer(&offer.to_bytes()).encode();
                let sent = self
                    .signal
                    .send(&SignalMessage::Mls {
                        from_peer: 0,
                        to_peer: Some(HOST_PEER_ID),
                        payload,
                    })
                    .await;
                if sent.is_ok() {
                    lock(&self.core.input_keys).insert(HOST_PEER_ID, secret);
                    self.core
                        .emit(SessionEvent::InputKeyReady { peer: HOST_PEER_ID });
                }
            }
            Err(err) => self.core.warn_with(SessionWarning::InputKeyFailed, err),
        }
    }
}
