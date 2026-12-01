#[cfg(test)]
mod tests;

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use quinn::crypto::rustls::QuicClientConfig;
use rustls::DigitallySignedStruct;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{WebPkiSupportedAlgorithms, aws_lc_rs};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio::sync::watch;
use tracing::{debug, info};

use coroom_transport::crypto::sha256_fingerprint;
use coroom_transport::proto::Alpn;

use crate::clock;
use crate::tls::CertResolver;

pub const PROBE_PERIOD: Duration = Duration::from_secs(600);

pub const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub struct UdpStatus {
    inner: Mutex<(Option<bool>, Option<i64>)>,
}

impl UdpStatus {
    pub fn get(&self) -> (Option<bool>, Option<i64>) {
        self.inner.lock().map(|inner| *inner).unwrap_or_default()
    }

    fn set(&self, reachable: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            *inner = (Some(reachable), Some(clock::now()));
        }
    }
}

#[derive(Debug)]
struct OwnCertificate {
    resolver: Arc<CertResolver>,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for OwnCertificate {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if sha256_fingerprint(end_entity.as_ref()) == self.resolver.fingerprint() {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::PeerIncompatible(
            rustls::PeerIncompatible::Tls12NotOffered,
        ))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

pub async fn check(host: &str, port: u16, resolver: Arc<CertResolver>) -> bool {
    check_with(&mut Endpoints::default(), host, port, resolver).await
}

#[derive(Default)]
pub struct Endpoints {
    v4: Option<quinn::Endpoint>,
    v6: Option<quinn::Endpoint>,
}

impl Endpoints {
    fn for_addr(&mut self, addr: SocketAddr) -> Option<&quinn::Endpoint> {
        let (slot, local) = if addr.is_ipv6() {
            (&mut self.v6, SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)))
        } else {
            (&mut self.v4, SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)))
        };
        if slot.is_none() {
            *slot = quinn::Endpoint::client(local).ok();
        }
        slot.as_ref()
    }
}

pub async fn check_with(
    endpoints: &mut Endpoints,
    host: &str,
    port: u16,
    resolver: Arc<CertResolver>,
) -> bool {
    let attempt = async {
        let addr: SocketAddr = tokio::net::lookup_host((host, port)).await.ok()?.next()?;
        let mut tls =
            rustls::ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
                .with_protocol_versions(&[&rustls::version::TLS13])
                .ok()?
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(OwnCertificate {
                    resolver,
                    algorithms: aws_lc_rs::default_provider().signature_verification_algorithms,
                }))
                .with_no_client_auth();
        tls.alpn_protocols = vec![Alpn::Http3.as_bytes().to_vec()];
        let crypto = QuicClientConfig::try_from(tls).ok()?;
        let endpoint = endpoints.for_addr(addr)?;
        let connection = endpoint
            .connect_with(quinn::ClientConfig::new(Arc::new(crypto)), addr, host)
            .ok()?
            .await
            .ok()?;
        connection.close(quinn::VarInt::from_u32(0), b"self-check");
        Some(())
    };
    matches!(
        tokio::time::timeout(PROBE_TIMEOUT, attempt).await,
        Ok(Some(()))
    )
}

pub async fn run(
    status: Arc<UdpStatus>,
    host: String,
    port: u16,
    resolver: Arc<CertResolver>,
    mut stop: watch::Receiver<bool>,
) {
    let mut endpoints = Endpoints::default();
    loop {
        let reachable = check_with(&mut endpoints, &host, port, Arc::clone(&resolver)).await;
        status.set(reachable);
        if reachable {
            debug!(%host, port, "UDP self-check passed");
        } else {
            info!(
                %host,
                port,
                "UDP self-check failed: the server cannot reach itself over UDP (check the UDP \
                 port; a NAT without hairpinning gives this result too)"
            );
        }
        tokio::select! {
            () = tokio::time::sleep(PROBE_PERIOD) => {}
            _ = stop.changed() => return,
        }
    }
}
