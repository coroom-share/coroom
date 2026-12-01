use std::sync::Arc;

use coroom_proto::Alpn;

use super::admitted::{Admitted, AdmittedClientVerifier};
use super::trust::{FingerprintVerifier, ServerTrust};
use super::verify::{PeerServerVerifier, signature_algorithms};
use super::{IdentityKey, PublicKey, aes_gcm_accelerated, provider};
use crate::TransportError;

pub(crate) fn peer_server_config(
    identity: &IdentityKey,
    admitted: Admitted,
) -> Result<rustls::ServerConfig, TransportError> {
    let mut config = rustls::ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_client_cert_verifier(Arc::new(AdmittedClientVerifier::new(admitted)))
        .with_cert_resolver(identity.resolver());
    config.ignore_client_order = !aes_gcm_accelerated();
    config.alpn_protocols = vec![Alpn::P2p.as_bytes().to_vec()];
    Ok(config)
}

pub(crate) fn peer_client_config(
    identity: &IdentityKey,
    expected: PublicKey,
) -> Result<rustls::ClientConfig, TransportError> {
    let mut config = rustls::ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PeerServerVerifier::new(expected)))
        .with_client_cert_resolver(identity.resolver());
    config.enable_sni = false;
    config.alpn_protocols = vec![Alpn::P2p.as_bytes().to_vec()];
    Ok(config)
}

pub(crate) fn server_client_config(
    trust: &ServerTrust,
    alpn: Alpn,
) -> Result<rustls::ClientConfig, TransportError> {
    server_client_config_with(trust, &[alpn.as_bytes()])
}

pub(crate) fn server_client_config_with(
    trust: &ServerTrust,
    alpns: &[&[u8]],
) -> Result<rustls::ClientConfig, TransportError> {
    let builder = rustls::ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?;
    let mut config = match trust {
        ServerTrust::Fingerprint(fingerprint) => builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(FingerprintVerifier {
                fingerprint: fingerprint.to_ascii_lowercase(),
                algorithms: signature_algorithms(),
            }))
            .with_no_client_auth(),
        ServerTrust::Roots(roots) => builder
            .with_root_certificates(Arc::clone(roots))
            .with_no_client_auth(),
        ServerTrust::Inspect(_) => {
            return Err(TransportError::Tls(
                "inspection trust only serves to check a server".to_owned(),
            ));
        }
    };
    config.alpn_protocols = alpns.iter().map(|alpn| alpn.to_vec()).collect();
    Ok(config)
}
