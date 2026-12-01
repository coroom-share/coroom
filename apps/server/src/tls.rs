mod der;
mod pem;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;

use coroom_transport::proto::Alpn;
use coroom_transport::tls as coroom_tls;

use crate::ServerError;
use crate::config::{Config, TlsMode};

pub use der::certificate_validity;
pub use pem::{read_pem, self_signed_cert_path};

pub const SELF_SIGNED_CERT_FILE: &str = "server.crt";

pub const SELF_SIGNED_KEY_FILE: &str = "server.key";

#[derive(Debug)]
pub struct TlsMaterial {
    pub certs: Vec<CertificateDer<'static>>,
    pub key: PrivateKeyDer<'static>,
    pub fingerprint: String,
}

impl TlsMaterial {
    pub fn load(config: &Config) -> Result<Self, ServerError> {
        match config.tls_mode {
            TlsMode::SelfSigned => {
                pem::load_or_generate_self_signed(&config.data_dir, &config.public_host)
            }
            TlsMode::Files => {
                let cert = config
                    .tls_cert
                    .as_deref()
                    .ok_or(ServerError::MissingSetting("COROOM_TLS_CERT"))?;
                let key = config
                    .tls_key
                    .as_deref()
                    .ok_or(ServerError::MissingSetting("COROOM_TLS_KEY"))?;
                read_pem(cert, key)
            }
        }
    }

    pub fn certified_key(&self) -> Result<Arc<CertifiedKey>, ServerError> {
        let key = aws_lc_rs::sign::any_supported_type(&self.key)
            .map_err(|err| ServerError::Tls(err.to_string()))?;
        Ok(Arc::new(CertifiedKey::new(self.certs.clone(), key)))
    }

    pub fn validity(&self) -> Option<(i64, i64)> {
        certificate_validity(self.certs.first()?.as_ref())
    }

    pub fn quic_server_config(&self) -> Result<rustls::ServerConfig, ServerError> {
        quic_server_config(Arc::new(CertResolver::new(self)?))
    }
}

#[derive(Debug)]
pub struct CertResolver {
    key: Arc<CertifiedKey>,
    fingerprint: String,
    validity: Option<(i64, i64)>,
}

impl CertResolver {
    pub fn new(material: &TlsMaterial) -> Result<Self, ServerError> {
        Ok(Self {
            key: material.certified_key()?,
            fingerprint: material.fingerprint.clone(),
            validity: material.validity(),
        })
    }

    pub fn fingerprint(&self) -> String {
        self.fingerprint.clone()
    }

    pub fn validity(&self) -> Option<(i64, i64)> {
        self.validity
    }
}

impl ResolvesServerCert for CertResolver {
    fn resolve(&self, _client_hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(Arc::clone(&self.key))
    }
}

pub fn quic_server_config(
    resolver: Arc<CertResolver>,
) -> Result<rustls::ServerConfig, ServerError> {
    quic_server_config_for(resolver, coroom_tls::aes_gcm_accelerated())
}

fn quic_server_config_for(
    resolver: Arc<CertResolver>,
    aes_gcm_accelerated: bool,
) -> Result<rustls::ServerConfig, ServerError> {
    let mut config = server_config(resolver, &[&rustls::version::TLS13], aes_gcm_accelerated)?;
    config.alpn_protocols = vec![Alpn::Http3.as_bytes().to_vec()];
    Ok(config)
}

pub fn tcp_server_config(resolver: Arc<CertResolver>) -> Result<rustls::ServerConfig, ServerError> {
    tcp_server_config_for(resolver, coroom_tls::aes_gcm_accelerated())
}

fn tcp_server_config_for(
    resolver: Arc<CertResolver>,
    aes_gcm_accelerated: bool,
) -> Result<rustls::ServerConfig, ServerError> {
    let versions = [&rustls::version::TLS13, &rustls::version::TLS12];
    let mut config = server_config(resolver, &versions, aes_gcm_accelerated)?;
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

fn server_config(
    resolver: Arc<CertResolver>,
    versions: &[&'static rustls::SupportedProtocolVersion],
    aes_gcm_accelerated: bool,
) -> Result<rustls::ServerConfig, ServerError> {
    let mut config =
        rustls::ServerConfig::builder_with_provider(coroom_tls::provider_for(aes_gcm_accelerated))
            .with_protocol_versions(versions)
            .map_err(|err| ServerError::Tls(err.to_string()))?
            .with_no_client_auth()
            .with_cert_resolver(resolver);
    config.ignore_client_order = !aes_gcm_accelerated;
    Ok(config)
}
