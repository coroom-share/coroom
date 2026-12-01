use ed25519_dalek::{Signer as _, SigningKey};
use openmls::prelude::tls_codec::Deserialize as _;
use openmls::prelude::{
    BasicCredential, Credential, CredentialWithKey, KeyPackage, MlsGroupJoinConfig, MlsMessageIn,
    MlsMessageOut, PURE_PLAINTEXT_WIRE_FORMAT_POLICY,
};
use openmls_traits::signatures::{Signer, SignerError};
use openmls_traits::types::SignatureScheme;

use super::error::{MlsError, group_error};
use crate::identity::{Identity, PUBLIC_KEY_LENGTH};

pub(super) struct IdentitySigner(SigningKey);

impl IdentitySigner {
    pub(super) fn new(identity: &Identity) -> Self {
        Self(identity.signing_key().clone())
    }

    pub(super) fn public_key(&self) -> [u8; PUBLIC_KEY_LENGTH] {
        self.0.verifying_key().to_bytes()
    }

    pub(super) fn credential(&self) -> CredentialWithKey {
        let public_key = self.public_key();
        CredentialWithKey {
            credential: BasicCredential::new(public_key.to_vec()).into(),
            signature_key: public_key.to_vec().into(),
        }
    }
}

impl Signer for IdentitySigner {
    fn sign(&self, payload: &[u8]) -> Result<Vec<u8>, SignerError> {
        Ok(self.0.sign(payload).to_bytes().to_vec())
    }

    fn signature_scheme(&self) -> SignatureScheme {
        SignatureScheme::ED25519
    }
}

pub(super) fn member_key(
    credential_identity: &[u8],
    signature_key: &[u8],
) -> Result<[u8; PUBLIC_KEY_LENGTH], MlsError> {
    if credential_identity != signature_key {
        return Err(MlsError::CredentialMismatch);
    }
    signature_key
        .try_into()
        .map_err(|_| MlsError::CredentialMismatch)
}

pub(super) fn credential_identity(credential: &Credential) -> Result<Vec<u8>, MlsError> {
    BasicCredential::try_from(credential.clone())
        .map(|basic| basic.identity().to_vec())
        .map_err(|_| MlsError::CredentialMismatch)
}

pub(super) fn key_package_member_key(
    key_package: &KeyPackage,
) -> Result<[u8; PUBLIC_KEY_LENGTH], MlsError> {
    let leaf = key_package.leaf_node();
    member_key(
        &credential_identity(leaf.credential())?,
        leaf.signature_key().as_slice(),
    )
}

pub(super) fn join_config() -> MlsGroupJoinConfig {
    MlsGroupJoinConfig::builder()
        .wire_format_policy(PURE_PLAINTEXT_WIRE_FORMAT_POLICY)
        .use_ratchet_tree_extension(true)
        .build()
}

pub(super) fn serialize(message: &MlsMessageOut) -> Result<Vec<u8>, MlsError> {
    message.to_bytes().map_err(group_error)
}

pub(super) fn deserialize(message: &[u8]) -> Result<MlsMessageIn, MlsError> {
    MlsMessageIn::tls_deserialize_exact(message).map_err(|err| MlsError::Malformed(err.to_string()))
}
