use std::sync::{Arc, Mutex, PoisonError};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};

use super::provider;
use super::trust::ServerTrust;
use super::verify::{signature_algorithms, tls12_rejected};
use crate::TransportError;
use coroom_crypto::sha256_fingerprint;

#[derive(Debug, Default)]
pub struct CertificateInspection {
    seen: Mutex<Option<InspectedCertificate>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectedCertificate {
    pub fingerprint: String,
    pub untrusted: Option<String>,
}

impl CertificateInspection {
    pub fn certificate(&self) -> Option<InspectedCertificate> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, certificate: InspectedCertificate) {
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(certificate);
    }
}

#[derive(Debug)]
struct InspectingVerifier {
    inspection: Arc<CertificateInspection>,
    roots: Option<Arc<dyn ServerCertVerifier>>,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for InspectingVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let untrusted = match &self.roots {
            Some(roots) => roots
                .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
                .err()
                .map(|err| err.to_string()),
            None => Some("no system trust roots".to_owned()),
        };
        self.inspection.record(InspectedCertificate {
            fingerprint: sha256_fingerprint(end_entity.as_ref()),
            untrusted,
        });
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

pub(crate) fn inspecting_client_config(
    inspection: &Arc<CertificateInspection>,
    alpns: &[&[u8]],
) -> Result<rustls::ClientConfig, TransportError> {
    let roots = match ServerTrust::system_roots() {
        Ok(ServerTrust::Roots(roots)) => {
            rustls::client::WebPkiServerVerifier::builder_with_provider(roots, provider())
                .build()
                .ok()
                .map(|verifier| verifier as Arc<dyn ServerCertVerifier>)
        }
        _ => None,
    };
    let mut config = rustls::ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(InspectingVerifier {
            inspection: Arc::clone(inspection),
            roots,
            algorithms: signature_algorithms(),
        }))
        .with_no_client_auth();
    config.alpn_protocols = alpns.iter().map(|alpn| alpn.to_vec()).collect();
    Ok(config)
}
