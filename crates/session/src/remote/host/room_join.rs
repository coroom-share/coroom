use coroom_transport::PublicKey;
use coroom_transport::crypto::hpke;
use coroom_transport::crypto::{SafetyNumber, sha256_fingerprint};
use coroom_transport::proto::signal::SignalMessage;

use super::room::{Member, Room};
use super::{crypto, send, truncate_name};
use crate::remote::SessionWarning;
use crate::remote::wire::Payload;
use crate::remote::{GuestStatus, SessionEvent, lock};
use crate::{GuestId, Permissions, SessionError};

pub(super) type Peer = (u64, String, Option<u64>, Option<String>);

impl Room {
    async fn kick(&self, guest: GuestId) -> Result<(), SessionError> {
        send(&self.ctx.signal, SignalMessage::Kick { peer_id: guest.0 }).await
    }

    pub(super) async fn on_peer_joined(
        &mut self,
        guest: GuestId,
        identity_pk: PublicKey,
        key_package: &[u8],
        (user, name, avatar, device): Peer,
    ) -> Result<(), SessionError> {
        let name = match &device {
            Some(device) => truncate_name(&format!("{name} ({device})")),
            None => name,
        };
        let own = self.ctx.core.identity.public_key();
        if identity_pk == own {
            self.ctx.core.warn_with(
                SessionWarning::SameIdentity { who: name.clone() },
                "same identity as the host (same --data-dir?)",
            );
            return self.kick(guest).await;
        }
        let change = match self.group.add_member(key_package) {
            Ok(change) => change,
            Err(err) => {
                self.ctx
                    .core
                    .warn_with(SessionWarning::GuestJoinFailed { who: name.clone() }, err);
                return self.kick(guest).await;
            }
        };
        let Some(added) = change.added else {
            return Err(SessionError::Crypto(
                "the commit did not add the guest".to_owned(),
            ));
        };
        if added.public_key != identity_pk {
            self.ctx.core.warn_with(
                SessionWarning::GuestJoinFailed { who: name.clone() },
                "an identity different from its KeyPackage's",
            );
            let removal = self
                .group
                .remove_member(added.leaf_index)
                .map_err(crypto("MLS"))?;
            self.ctx.install(
                removal.epoch,
                &self.group.media_keys().map_err(crypto("MLS"))?,
            );
            self.install_chat_key(true);
            return self.kick(guest).await;
        }

        self.ctx.endpoint.admit(identity_pk);
        let commit = Payload::Commit(&change.commit).encode();
        let existing: Vec<GuestId> = self.members.keys().copied().collect();
        for other in existing {
            self.mls(other, commit.clone()).await?;
        }
        let Some(welcome) = &change.welcome else {
            return Err(SessionError::Crypto("the Welcome is missing".to_owned()));
        };
        self.mls(guest, Payload::Welcome(welcome).encode()).await?;
        match hpke::signed_pq_key(&self.ctx.core.identity) {
            Ok(key) => self.mls(guest, Payload::HostPqKey(&key).encode()).await?,
            Err(err) => self.ctx.core.warn_with(
                SessionWarning::GuestInputDisabled { who: name.clone() },
                format_args!("no X-Wing key: {err}"),
            ),
        }
        self.send_candidates(guest).await?;

        self.install_chat_key(false);
        let keys = self.group.media_keys().map_err(crypto("MLS"))?;
        *lock(&self.ctx.pending) = Some((change.epoch, keys));
        self.members.insert(
            guest,
            Member {
                key: identity_pk,
                leaf: added.leaf_index,
            },
        );
        let safety_number = SafetyNumber::between(&own, &identity_pk);
        let fingerprint = sha256_fingerprint(&identity_pk);
        let permissions = Permissions::on_entry(self.ctx.config.guests_muted);
        lock(&self.ctx.core.guests).insert(
            guest,
            GuestStatus {
                guest,
                user,
                name: name.clone(),
                avatar,
                public_key: identity_pk,
                fingerprint: fingerprint.clone(),
                safety_number,
                permissions,
                leaf: added.leaf_index,
                path: None,
                remote: None,
                rtt_ms: None,
                target_kbps: None,
                link_kbps: None,
                candidates: Vec::new(),
                input_key: false,
                input: Default::default(),
                gamepad: None,
                gamepad_problem: None,
                can_host: false,
                device,
                video_paused: false,
            },
        );
        self.ctx.core.emit(SessionEvent::GuestJoined {
            guest,
            user,
            name,
            fingerprint,
            safety_number,
            permissions,
        });
        Ok(())
    }
}
