use std::fmt;

use openmls::prelude::KeyPackage;
use openmls::prelude::tls_codec::Serialize as _;
use openmls_rust_crypto::OpenMlsRustCrypto;

use super::CIPHERSUITE;
use super::error::{MlsError, group_error};
use super::signer::IdentitySigner;
use crate::identity::Identity;

pub struct KeyPackageBundle {
    pub(super) provider: OpenMlsRustCrypto,
    pub(super) signer: IdentitySigner,
    key_package: Vec<u8>,
}

impl KeyPackageBundle {
    pub fn generate(identity: &Identity) -> Result<(Vec<u8>, KeyPackageBundle), MlsError> {
        let provider = OpenMlsRustCrypto::default();
        let signer = IdentitySigner::new(identity);
        let bundle = KeyPackage::builder()
            .build(CIPHERSUITE, &provider, &signer, signer.credential())
            .map_err(group_error)?;
        let key_package = bundle
            .key_package()
            .tls_serialize_detached()
            .map_err(|err| MlsError::Malformed(err.to_string()))?;
        Ok((
            key_package.clone(),
            KeyPackageBundle {
                provider,
                signer,
                key_package,
            },
        ))
    }

    pub fn key_package(&self) -> &[u8] {
        &self.key_package
    }
}

impl fmt::Debug for KeyPackageBundle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyPackageBundle").finish_non_exhaustive()
    }
}
