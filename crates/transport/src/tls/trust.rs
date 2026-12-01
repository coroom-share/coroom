use std::sync::{Arc, PoisonError, RwLock};

use rustls::RootCertStore;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};

use super::inspect::CertificateInspection;
use super::verify::{rejected, tls12_rejected};
use crate::TransportError;
use coroom_crypto::sha256_fingerprint;

#[derive(Debug, Clone)]
pub enum ServerTrust {
    Fingerprint(String),
    Roots(Arc<RootCertStore>),
    Inspect(Arc<CertificateInspection>),
}

impl ServerTrust {
    pub fn inspect() -> (ServerTrust, Arc<CertificateInspection>) {
        let inspection = Arc::new(CertificateInspection::default());
        (ServerTrust::Inspect(Arc::clone(&inspection)), inspection)
    }

    pub fn system_roots() -> Result<ServerTrust, TransportError> {
        let loaded = rustls_native_certs::load_native_certs();
        let mut roots = RootCertStore::empty();
        let (mut added, _ignored) = roots.add_parsable_certificates(loaded.certs);
        let platform = PLATFORM_ROOTS
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        added += roots.add_parsable_certificates(platform).0;
        if added == 0 {
            let detail = loaded
                .errors
                .first()
                .map(|err| format!(": {err}"))
                .unwrap_or_default();
            return Err(TransportError::Tls(format!(
                "no system trust roots{detail}; use --trust-fingerprint with a self-signed server"
            )));
        }
        Ok(ServerTrust::Roots(Arc::new(roots)))
    }
}

static PLATFORM_ROOTS: RwLock<Vec<CertificateDer<'static>>> = RwLock::new(Vec::new());

pub fn set_platform_roots(certs: Vec<Vec<u8>>) {
    *PLATFORM_ROOTS
        .write()
        .unwrap_or_else(PoisonError::into_inner) =
        certs.into_iter().map(CertificateDer::from).collect();
}

pub fn set_platform_roots_pem(pem: &str) -> usize {
    use rustls::pki_types::pem::PemObject;
    let certs: Vec<Vec<u8>> = CertificateDer::pem_slice_iter(pem.as_bytes())
        .filter_map(Result::ok)
        .filter(|cert| RootCertStore::empty().add(cert.clone()).is_ok())
        .map(|cert| cert.as_ref().to_vec())
        .collect();
    let count = certs.len();
    set_platform_roots(certs);
    count
}

#[derive(Debug)]
pub(super) struct FingerprintVerifier {
    pub(super) fingerprint: String,
    pub(super) algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for FingerprintVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if sha256_fingerprint(end_entity.as_ref()) != self.fingerprint {
            return Err(rejected());
        }
        Ok(ServerCertVerified::assertion())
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
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}
