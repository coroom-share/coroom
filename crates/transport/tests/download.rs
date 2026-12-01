use std::sync::Arc;

use coroom_transport::download::{Response, get_with};
use coroom_transport::tls::ServerTrust;
use http::StatusCode;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn reply(request: &str, body: &[u8], ranges: bool) -> Vec<u8> {
    if request.starts_with("get /a ") {
        return b"HTTP/1.1 302 Found\r\nlocation: /b\r\ncontent-length: 0\r\n\r\n".to_vec();
    }
    let from = request
        .lines()
        .find_map(|line| line.strip_prefix("range: bytes="))
        .and_then(|rest| rest.trim_end_matches('-').parse::<usize>().ok())
        .filter(|_| ranges);
    let mut out = match from {
        Some(from) => format!(
            "HTTP/1.1 206 Partial Content\r\ncontent-range: bytes {from}-{}/{}\r\ncontent-length: {}\r\n\r\n",
            body.len() - 1,
            body.len(),
            body.len() - from
        )
        .into_bytes(),
        None => format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", body.len()).into_bytes(),
    };
    out.extend_from_slice(&body[from.unwrap_or(0)..]);
    out
}

async fn server(body: Vec<u8>, ranges: bool) -> (std::net::SocketAddr, String) {
    let key = rcgen::KeyPair::generate().expect("key");
    let params = rcgen::CertificateParams::new(vec!["localhost".to_owned()]).expect("params");
    let cert = params.self_signed(&key).expect("certificate");
    let fingerprint = coroom_transport::crypto::sha256_fingerprint(cert.der());
    let der = rustls::pki_types::PrivateKeyDer::try_from(key.serialize_der()).expect("key");
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])
    .expect("versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert.der().clone()], der)
    .expect("config");
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listen");
    let addr = listener.local_addr().expect("address");
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let body = body.clone();
            tokio::spawn(async move {
                let Ok(mut tls) = acceptor.accept(tcp).await else {
                    return;
                };
                let mut request = Vec::new();
                let mut buf = [0u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match tls.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => request.extend_from_slice(&buf[..n]),
                    }
                }
                let request = String::from_utf8_lossy(&request).to_ascii_lowercase();
                let _ = tls.write_all(&reply(&request, &body, ranges)).await;
                let _ = tls.shutdown().await;
            });
        }
    });
    (addr, fingerprint)
}

async fn read_all(response: &mut Response) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(chunk) = response.chunk().await.expect("chunk") {
        out.extend_from_slice(&chunk);
    }
    out
}

#[tokio::test]
async fn follows_redirects_and_resumes_with_range() {
    let body: Vec<u8> = (0..50_000u32).map(|i| (i % 251) as u8).collect();
    let (addr, fingerprint) = server(body.clone(), true).await;
    let trust = ServerTrust::Fingerprint(fingerprint);
    let url = format!("https://localhost:{}/a", addr.port());
    let headers = [("user-agent", "coroom/test".to_owned())];
    let mut whole = get_with(&url, &trust, &headers, 0).await.expect("get");
    assert_eq!(whole.status, StatusCode::OK);
    assert!(whole.url.ends_with("/b"), "{}", whole.url);
    assert_eq!(whole.content_length, Some(body.len() as u64));
    assert_eq!(read_all(&mut whole).await, body);

    let mut rest = get_with(&url, &trust, &headers, 20_000)
        .await
        .expect("range");
    assert_eq!(rest.status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(rest.range, Some((20_000, Some(body.len() as u64))));
    assert_eq!(read_all(&mut rest).await, body[20_000..]);
}

#[tokio::test]
async fn a_server_without_ranges_sends_everything_again() {
    let body = b"example coroom".repeat(100);
    let (addr, fingerprint) = server(body.clone(), false).await;
    let trust = ServerTrust::Fingerprint(fingerprint);
    let url = format!("https://localhost:{}/b", addr.port());
    let mut response = get_with(&url, &trust, &[], 300).await.expect("get");
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.range, None);
    assert_eq!(read_all(&mut response).await, body);
}
