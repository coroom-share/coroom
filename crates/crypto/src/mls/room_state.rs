use std::fmt;

use openmls::prelude::OpenMlsProvider;
use zeroize::Zeroizing;

use super::error::{MlsError, group_error};
use super::signer::{credential_identity, member_key};
use super::{Member, RoomGroup, SFRAME_EXPORTER_LABEL};
use crate::chat::{CHAT_EXPORTER_LABEL, CHAT_KEY_LENGTH, ChatKey, chat_key_context};
use crate::identity::PUBLIC_KEY_LENGTH;
use crate::sframe::{MEDIA_KEY_LENGTH, MediaKey, media_key_context};

impl RoomGroup {
    pub fn epoch(&self) -> u64 {
        self.group.epoch().as_u64()
    }

    pub fn is_active(&self) -> bool {
        self.group.is_active()
    }

    pub fn members(&self) -> Vec<Member> {
        self.group
            .members()
            .filter_map(|member| {
                let identity = credential_identity(&member.credential).ok()?;
                let public_key = member_key(&identity, &member.signature_key).ok()?;
                Some(Member {
                    leaf_index: member.index.u32(),
                    public_key,
                })
            })
            .collect()
    }

    pub(super) fn checked_members(&self) -> Result<Vec<Member>, MlsError> {
        self.group
            .members()
            .map(|member| {
                let identity = credential_identity(&member.credential)?;
                Ok(Member {
                    leaf_index: member.index.u32(),
                    public_key: member_key(&identity, &member.signature_key)?,
                })
            })
            .collect()
    }

    pub fn own_leaf_index(&self) -> u32 {
        self.group.own_leaf_index().u32()
    }

    pub fn host_leaf_index(&self) -> u32 {
        self.host_leaf
    }

    pub fn own_public_key(&self) -> [u8; PUBLIC_KEY_LENGTH] {
        self.signer.public_key()
    }

    pub fn export_secret(
        &self,
        label: &str,
        context: &[u8],
        len: usize,
    ) -> Result<Zeroizing<Vec<u8>>, MlsError> {
        self.ensure_active()?;
        self.group
            .export_secret(self.provider.crypto(), label, context, len)
            .map(Zeroizing::new)
            .map_err(group_error)
    }

    pub fn media_keys(&self) -> Result<Vec<(u32, MediaKey)>, MlsError> {
        let epoch = self.epoch();
        self.members()
            .into_iter()
            .map(|member| {
                let context = media_key_context(member.leaf_index, epoch);
                let secret =
                    self.export_secret(SFRAME_EXPORTER_LABEL, &context, MEDIA_KEY_LENGTH)?;
                let mut key = MediaKey::new([0u8; MEDIA_KEY_LENGTH]);
                key.copy_from_slice(&secret);
                Ok((member.leaf_index, key))
            })
            .collect()
    }

    pub fn chat_key(&self) -> Result<ChatKey, MlsError> {
        let epoch = self.epoch();
        let secret = self.export_secret(
            CHAT_EXPORTER_LABEL,
            &chat_key_context(epoch),
            CHAT_KEY_LENGTH,
        )?;
        let mut key = [0u8; CHAT_KEY_LENGTH];
        key.copy_from_slice(&secret);
        Ok(ChatKey::new(epoch, key))
    }

    pub(super) fn ensure_active(&self) -> Result<(), MlsError> {
        if self.group.is_active() {
            Ok(())
        } else {
            Err(MlsError::Inactive)
        }
    }

    pub(super) fn ensure_host(&self) -> Result<(), MlsError> {
        self.ensure_active()?;
        if self.own_leaf_index() == self.host_leaf {
            Ok(())
        } else {
            Err(MlsError::UnauthorizedCommit {
                sender: Some(self.own_leaf_index()),
            })
        }
    }
}

impl fmt::Debug for RoomGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RoomGroup")
            .field("epoch", &self.epoch())
            .field("own_leaf_index", &self.own_leaf_index())
            .field("members", &self.group.members().count())
            .finish_non_exhaustive()
    }
}
