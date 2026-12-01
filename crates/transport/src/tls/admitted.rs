use std::collections::HashSet;
use std::sync::{Arc, RwLock};

use rustls::client::danger::HandshakeSignatureValid;
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::{CertificateDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, SignatureScheme};

use super::PublicKey;
use super::verify::{
    raw_key_of, rejected, signature_algorithms, tls12_rejected, verify_raw_signature,
};

#[derive(Debug, Clone, Default)]
pub(crate) struct Admitted(Arc<RwLock<HashSet<PublicKey>>>);

impl Admitted {
    pub(crate) fn insert(&self, key: PublicKey) {
        if let Ok(mut set) = self.0.write() {
            set.insert(key);
        }
    }

    pub(crate) fn remove(&self, key: &PublicKey) {
        if let Ok(mut set) = self.0.write() {
            set.remove(key);
        }
    }

    pub(crate) fn contains(&self, key: &PublicKey) -> bool {
        self.0.read().is_ok_and(|set| set.contains(key))
    }
}

#[derive(Debug)]
pub(super) struct AdmittedClientVerifier {
    admitted: Admitted,
    algorithms: WebPkiSupportedAlgorithms,
}

impl AdmittedClientVerifier {
    pub(super) fn new(admitted: Admitted) -> Self {
        Self {
            admitted,
            algorithms: signature_algorithms(),
        }
    }
}

impl ClientCertVerifier for AdmittedClientVerifier {
    fn offer_client_auth(&self) -> bool {
        true
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        let key = raw_key_of(end_entity, intermediates)?;
        if !self.admitted.contains(&key) {
            return Err(rejected());
        }
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        tls12_rejected()
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_raw_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}
