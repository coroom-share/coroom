use std::sync::{Arc, Mutex};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CipherSuite, DigitallySignedStruct, SignatureScheme};

use coroom_transport::crypto::sha256_fingerprint;

use crate::tls::pem::generate_self_signed_pem;
use crate::tls::{CertResolver, quic_server_config_for, tcp_server_config, tcp_server_config_for};

#[derive(Debug, Default)]
struct Capture(Mutex<Option<Vec<u8>>>);

impl ServerCertVerifier for Capture {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if let Ok(mut cert) = self.0.lock() {
            *cert = Some(end_entity.as_ref().to_vec());
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        aws_lc_rs::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn handshake(
    server: &Arc<rustls::ServerConfig>,
    name: &str,
    alpn: &[u8],
) -> Option<(Vec<u8>, CipherSuite)> {
    let capture = Arc::new(Capture::default());
    let mut config =
        rustls::ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .ok()?
            .dangerous()
            .with_custom_certificate_verifier(Arc::clone(&capture) as Arc<_>)
            .with_no_client_auth();
    config.alpn_protocols = vec![alpn.to_vec()];
    let name = ServerName::try_from(name.to_owned()).ok()?;
    let mut client = rustls::ClientConnection::new(Arc::new(config), name).ok()?;
    let mut server = rustls::ServerConnection::new(Arc::clone(server)).ok()?;
    for _ in 0..8 {
        let mut buffer = Vec::new();
        client.write_tls(&mut buffer).ok()?;
        server.read_tls(&mut buffer.as_slice()).ok()?;
        server.process_new_packets().ok()?;
        buffer.clear();
        server.write_tls(&mut buffer).ok()?;
        client.read_tls(&mut buffer.as_slice()).ok()?;
        client.process_new_packets().ok()?;
        if !client.is_handshaking() && !server.is_handshaking() {
            assert_eq!(client.alpn_protocol(), Some(alpn));
            let suite = client.negotiated_cipher_suite()?.suite();
            return Some((capture.0.lock().ok()?.clone()?, suite));
        }
    }
    None
}

#[test]
fn tcp_serves_the_certificate_with_h2_and_http11() {
    let (material, _, _) = generate_self_signed_pem("coroom.example.com").expect("certificate");
    let resolver = Arc::new(CertResolver::new(&material).expect("resolver"));
    let config = Arc::new(tcp_server_config(resolver).expect("TCP"));
    for alpn in [&b"h2"[..], b"http/1.1"] {
        let (cert, _) = handshake(&config, "coroom.example.com", alpn).expect("handshake");
        assert_eq!(sha256_fingerprint(&cert), material.fingerprint);
    }
}

#[test]
fn a_server_without_aes_hardware_imposes_chacha20() {
    let (material, _, _) = generate_self_signed_pem("coroom.example.com").expect("certificate");
    let resolver = Arc::new(CertResolver::new(&material).expect("resolver"));
    for (aes_gcm_accelerated, expected) in [
        (true, CipherSuite::TLS13_AES_256_GCM_SHA384),
        (false, CipherSuite::TLS13_CHACHA20_POLY1305_SHA256),
    ] {
        let quic = quic_server_config_for(Arc::clone(&resolver), aes_gcm_accelerated);
        let tcp = tcp_server_config_for(Arc::clone(&resolver), aes_gcm_accelerated);
        for (config, alpn) in [(quic, &b"h3"[..]), (tcp, b"h2")] {
            let config = Arc::new(config.expect("configuration"));
            let (_, suite) = handshake(&config, "coroom.example.com", alpn).expect("handshake");
            assert_eq!(suite, expected, "hardware AES: {aes_gcm_accelerated}");
        }
    }
}
