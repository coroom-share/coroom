use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use bytes::{Buf, Bytes};
use coroom_server::tls;
use http::{Request, StatusCode, header};
use http_body_util::{BodyExt, Empty};
use hyper_util::rt::TokioIo;
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use serde_json::Value;

pub const TIMEOUT: Duration = Duration::from_secs(10);

pub struct Http3Client {
    endpoint: quinn::Endpoint,
    connection: quinn::Connection,
    send_request: h3::client::SendRequest<h3_quinn::OpenStreams, Bytes>,
    driver: tokio::task::JoinHandle<()>,
}

fn roots(data_dir: &Path) -> rustls::RootCertStore {
    let cert_path = tls::self_signed_cert_path(data_dir);
    let mut roots = rustls::RootCertStore::empty();
    for cert in CertificateDer::pem_file_iter(&cert_path).expect("PEM certificate") {
        roots.add(cert.expect("certificate")).expect("trust root");
    }
    roots
}

impl Http3Client {
    pub async fn connect(server: SocketAddr, data_dir: &Path) -> Self {
        let roots = roots(data_dir);

        let mut tls_config =
            rustls::ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
                .with_protocol_versions(&[&rustls::version::TLS13])
                .expect("TLS 1.3")
                .with_root_certificates(roots)
                .with_no_client_auth();
        tls_config.alpn_protocols = vec![b"h3".to_vec()];
        let quic_config = quinn::crypto::rustls::QuicClientConfig::try_from(tls_config)
            .expect("QUIC configuration");
        let local: SocketAddr = if server.is_ipv6() {
            "[::]:0".parse().expect("address")
        } else {
            "0.0.0.0:0".parse().expect("address")
        };
        let mut endpoint = quinn::Endpoint::client(local).expect("QUIC client");
        endpoint.set_default_client_config(quinn::ClientConfig::new(Arc::new(quic_config)));

        let connecting = endpoint.connect(server, "localhost").expect("connection");
        let connection = tokio::time::timeout(TIMEOUT, connecting)
            .await
            .expect("handshake in time")
            .expect("handshake QUIC");
        assert_eq!(
            connection
                .handshake_data()
                .and_then(|data| data.downcast::<quinn::crypto::rustls::HandshakeData>().ok())
                .and_then(|data| data.protocol),
            Some(b"h3".to_vec()),
            "negotiated ALPN"
        );

        let (mut h3_conn, send_request) =
            h3::client::new(h3_quinn::Connection::new(connection.clone()))
                .await
                .expect("HTTP/3 connection");
        let driver = tokio::spawn(async move {
            let _ = std::future::poll_fn(|cx| h3_conn.poll_close(cx)).await;
        });

        Self {
            endpoint,
            connection,
            send_request,
            driver,
        }
    }

    pub async fn get(&self, path: &str) -> Reply {
        let request = Request::get(format!("https://localhost{path}"))
            .body(())
            .expect("request");
        let mut send_request = self.send_request.clone();
        let exchange = async move {
            let mut stream = send_request.send_request(request).await.expect("send");
            stream.finish().await.expect("end of the request");
            let response = stream.recv_response().await.expect("response");
            let mut body = Vec::new();
            while let Some(mut chunk) = stream.recv_data().await.expect("body") {
                while chunk.has_remaining() {
                    let part = chunk.chunk();
                    body.extend_from_slice(part);
                    let len = part.len();
                    chunk.advance(len);
                }
            }
            (response, body)
        };
        let (response, body) = tokio::time::timeout(TIMEOUT, exchange)
            .await
            .expect("HTTP/3 response in time");
        reply(response.status(), response.headers(), &body)
    }

    pub async fn close(self) {
        drop(self.send_request);
        self.connection.close(quinn::VarInt::from_u32(0), b"done");
        self.driver.abort();
        let _ = tokio::time::timeout(TIMEOUT, self.endpoint.wait_idle()).await;
    }
}

pub struct TcpClient {
    connector: tokio_rustls::TlsConnector,
}

impl TcpClient {
    pub fn new(data_dir: &Path) -> Self {
        let mut config =
            rustls::ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
                .with_safe_default_protocol_versions()
                .expect("TLS versions")
                .with_root_certificates(roots(data_dir))
                .with_no_client_auth();
        config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        Self {
            connector: tokio_rustls::TlsConnector::from(Arc::new(config)),
        }
    }

    pub async fn get(&self, server: SocketAddr, path: &str) -> Reply {
        let exchange = async {
            let stream = tokio::net::TcpStream::connect(server)
                .await
                .expect("TCP connection");
            let name = rustls::pki_types::ServerName::try_from("localhost").expect("name");
            let tls = self
                .connector
                .connect(name, stream)
                .await
                .expect("handshake TLS");
            assert_eq!(tls.get_ref().1.alpn_protocol(), Some(&b"h2"[..]), "HTTP/2");
            let (mut sender, connection) = hyper::client::conn::http2::handshake(
                hyper_util::rt::TokioExecutor::new(),
                TokioIo::new(tls),
            )
            .await
            .expect("handshake HTTP/2");
            tokio::spawn(connection);
            let request = Request::get(format!("https://localhost{path}"))
                .body(Empty::<Bytes>::new())
                .expect("request");
            let response = sender.send_request(request).await.expect("response");
            let status = response.status();
            let headers = response.headers().clone();
            let body = response
                .into_body()
                .collect()
                .await
                .expect("body")
                .to_bytes();
            (status, headers, body)
        };
        let (status, headers, body) = tokio::time::timeout(TIMEOUT, exchange)
            .await
            .expect("TCP response in time");
        reply(status, &headers, &body)
    }
}

pub struct Reply {
    pub status: StatusCode,
    pub alt_svc: Option<String>,
    pub content_type: Option<String>,
    pub json: Value,
    pub text: String,
}

fn reply(status: StatusCode, headers: &http::HeaderMap, body: &[u8]) -> Reply {
    let header_text = |name: header::HeaderName| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    Reply {
        status,
        alt_svc: header_text(header::ALT_SVC),
        content_type: header_text(header::CONTENT_TYPE),
        json: serde_json::from_slice(body).unwrap_or(Value::Null),
        text: String::from_utf8_lossy(body).into_owned(),
    }
}
