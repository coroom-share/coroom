use std::fmt;
use std::sync::Arc;

use rustls::SignatureScheme;
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::sign::CertifiedKey;

use super::{PublicKey, spki_from_ed25519_key};
use crate::TransportError;
use coroom_crypto::{Identity, sha256_fingerprint};

#[derive(Clone)]
pub(crate) struct IdentityKey {
    pub(super) certified: Arc<CertifiedKey>,
    public_key: PublicKey,
}

impl fmt::Debug for IdentityKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdentityKey")
            .field("fingerprint", &sha256_fingerprint(&self.public_key))
            .finish_non_exhaustive()
    }
}

impl IdentityKey {
    pub(crate) fn new(identity: &Identity) -> Result<Self, TransportError> {
        let mut der = identity
            .to_pkcs8_der()
            .map_err(|err| TransportError::Tls(err.to_string()))?;
        let key = aws_lc_rs::sign::any_eddsa_type(&PrivatePkcs8KeyDer::from(der.as_slice()));
        der.fill(0);
        let public_key = identity.public_key();
        let certified = CertifiedKey::new(
            vec![CertificateDer::from(spki_from_ed25519_key(&public_key))],
            key?,
        );
        Ok(Self {
            certified: Arc::new(certified),
            public_key,
        })
    }

    pub(crate) fn public_key(&self) -> PublicKey {
        self.public_key
    }

    pub(super) fn resolver(&self) -> Arc<RawKeyResolver> {
        Arc::new(RawKeyResolver(Arc::clone(&self.certified)))
    }
}

#[derive(Debug)]
pub(super) struct RawKeyResolver(Arc<CertifiedKey>);

impl rustls::client::ResolvesClientCert for RawKeyResolver {
    fn resolve(
        &self,
        _root_hint_subjects: &[&[u8]],
        _sigschemes: &[SignatureScheme],
    ) -> Option<Arc<CertifiedKey>> {
        Some(Arc::clone(&self.0))
    }

    fn only_raw_public_keys(&self) -> bool {
        true
    }

    fn has_certs(&self) -> bool {
        true
    }
}

impl rustls::server::ResolvesServerCert for RawKeyResolver {
    fn resolve(&self, _client_hello: rustls::server::ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(Arc::clone(&self.0))
    }

    fn only_raw_public_keys(&self) -> bool {
        true
    }
}
