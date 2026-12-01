use openmls::prelude::tls_codec::Deserialize as _;
use openmls::prelude::{
    KeyPackageIn, LeafNodeIndex, MlsGroup, MlsGroupCreateConfig, MlsMessageBodyIn, OpenMlsProvider,
    PURE_PLAINTEXT_WIRE_FORMAT_POLICY, ProcessedMessageContent, ProtocolVersion, Sender,
    StagedCommit, StagedWelcome,
};
use openmls_rust_crypto::OpenMlsRustCrypto;

use super::error::{MlsError, group_error};
use super::signer::{IdentitySigner, deserialize, join_config, key_package_member_key, serialize};
use super::{CIPHERSUITE, KeyPackageBundle, MembershipChange, Processed};
use crate::identity::Identity;

pub struct RoomGroup {
    pub(super) provider: OpenMlsRustCrypto,
    pub(super) signer: IdentitySigner,
    pub(super) group: MlsGroup,
    pub(super) host_leaf: u32,
}

impl RoomGroup {
    pub fn create(identity: &Identity) -> Result<RoomGroup, MlsError> {
        let provider = OpenMlsRustCrypto::default();
        let signer = IdentitySigner::new(identity);
        let config = MlsGroupCreateConfig::builder()
            .ciphersuite(CIPHERSUITE)
            .wire_format_policy(PURE_PLAINTEXT_WIRE_FORMAT_POLICY)
            .use_ratchet_tree_extension(true)
            .build();
        let group =
            MlsGroup::new(&provider, &signer, &config, signer.credential()).map_err(group_error)?;
        let host_leaf = group.own_leaf_index().u32();
        Ok(RoomGroup {
            provider,
            signer,
            group,
            host_leaf,
        })
    }

    pub fn join(welcome: &[u8], key_package: KeyPackageBundle) -> Result<RoomGroup, MlsError> {
        let MlsMessageBodyIn::Welcome(welcome) = deserialize(welcome)?.extract() else {
            return Err(MlsError::NotAWelcome);
        };
        let KeyPackageBundle {
            provider, signer, ..
        } = key_package;
        let staged = StagedWelcome::new_from_welcome(&provider, &join_config(), welcome, None)
            .map_err(group_error)?;
        let host_leaf = staged.welcome_sender_index().u32();
        let group = staged.into_group(&provider).map_err(group_error)?;
        let room = RoomGroup {
            provider,
            signer,
            group,
            host_leaf,
        };
        room.checked_members()?;
        Ok(room)
    }

    pub fn add_member(&mut self, key_package: &[u8]) -> Result<MembershipChange, MlsError> {
        self.ensure_host()?;
        let key_package = KeyPackageIn::tls_deserialize_exact(key_package)
            .map_err(|err| MlsError::InvalidKeyPackage(err.to_string()))?
            .validate(self.provider.crypto(), ProtocolVersion::Mls10)
            .map_err(|err| MlsError::InvalidKeyPackage(format!("{err:?}")))?;
        if key_package.ciphersuite() != CIPHERSUITE {
            return Err(MlsError::InvalidKeyPackage(
                "the ciphersuite is not coroom's".to_owned(),
            ));
        }
        let public_key = key_package_member_key(&key_package)?;
        if self.members().iter().any(|m| m.public_key == public_key) {
            return Err(MlsError::AlreadyMember);
        }
        let (commit, welcome, _group_info) = self
            .group
            .add_members(&self.provider, &self.signer, &[key_package])
            .map_err(group_error)?;
        self.group
            .merge_pending_commit(&self.provider)
            .map_err(group_error)?;
        let added = self
            .members()
            .into_iter()
            .find(|member| member.public_key == public_key);
        Ok(MembershipChange {
            commit: serialize(&commit)?,
            welcome: Some(serialize(&welcome)?),
            epoch: self.epoch(),
            added,
        })
    }

    pub fn remove_member(&mut self, leaf_index: u32) -> Result<MembershipChange, MlsError> {
        self.ensure_host()?;
        if leaf_index == self.own_leaf_index() {
            return Err(MlsError::CannotRemoveSelf);
        }
        let leaf = LeafNodeIndex::new(leaf_index);
        if self.group.member_at(leaf).is_none() {
            return Err(MlsError::UnknownMember(leaf_index));
        }
        let (commit, _welcome, _group_info) = self
            .group
            .remove_members(&self.provider, &self.signer, &[leaf])
            .map_err(group_error)?;
        self.group
            .merge_pending_commit(&self.provider)
            .map_err(group_error)?;
        Ok(MembershipChange {
            commit: serialize(&commit)?,
            welcome: None,
            epoch: self.epoch(),
            added: None,
        })
    }

    pub fn create_message(&mut self, data: &[u8]) -> Result<Vec<u8>, MlsError> {
        self.ensure_active()?;
        let message = self
            .group
            .create_message(&self.provider, &self.signer, data)
            .map_err(group_error)?;
        serialize(&message)
    }

    pub fn process(&mut self, message: &[u8]) -> Result<Processed, MlsError> {
        self.ensure_active()?;
        let message = deserialize(message)?
            .try_into_protocol_message()
            .map_err(|err| MlsError::Malformed(format!("{err:?}")))?;
        let processed = self
            .group
            .process_message(&self.provider, message)
            .map_err(group_error)?;
        let sender = match processed.sender() {
            Sender::Member(leaf) => Some(leaf.u32()),
            _ => None,
        };
        match processed.into_content() {
            ProcessedMessageContent::ApplicationMessage(message) => Ok(Processed::Application {
                sender_leaf: sender.ok_or(MlsError::Unsupported("external application"))?,
                data: message.into_bytes(),
            }),
            ProcessedMessageContent::StagedCommitMessage(staged) => {
                if sender != Some(self.host_leaf) {
                    return Err(MlsError::UnauthorizedCommit { sender });
                }
                self.merge_commit(*staged)
            }
            ProcessedMessageContent::OwnPendingCommit
            | ProcessedMessageContent::OwnPrivateMessage => Ok(Processed::Own),
            ProcessedMessageContent::ProposalMessage(_) => {
                Err(MlsError::Unsupported("standalone proposal"))
            }
            _ => Err(MlsError::Unsupported("external join")),
        }
    }

    fn merge_commit(&mut self, staged: StagedCommit) -> Result<Processed, MlsError> {
        let added_keys = staged
            .add_proposals()
            .map(|add| key_package_member_key(add.add_proposal().key_package()))
            .collect::<Result<Vec<_>, _>>()?;
        let removed: Vec<u32> = staged
            .remove_proposals()
            .map(|remove| remove.remove_proposal().removed().u32())
            .collect();
        let self_removed = staged.self_removed();
        self.group
            .merge_staged_commit(&self.provider, staged)
            .map_err(group_error)?;
        let epoch = self.epoch();
        if self_removed {
            return Ok(Processed::Removed { epoch });
        }
        let members = self.members();
        let added = added_keys
            .into_iter()
            .filter_map(|key| members.iter().copied().find(|m| m.public_key == key))
            .collect();
        Ok(Processed::Commit {
            epoch,
            added,
            removed,
        })
    }
}
