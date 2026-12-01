use std::sync::Arc;

use bytes::Bytes;
use http::{HeaderValue, Method, Request, StatusCode, header};
use http_body_util::Empty;
use hyper::body::Incoming;
use hyper_util::rt::{TokioExecutor, TokioIo};
use rustls::pki_types::ServerName;

use super::CONNECT_TIMEOUT;
use super::target::{Target, content_range};
use crate::TransportError;
use crate::eyeballs::first_to_connect;
use crate::quic::canonical;

pub(super) struct Raw {
    pub(super) status: StatusCode,
    pub(super) location: Option<String>,
    pub(super) content_length: Option<u64>,
    pub(super) range: Option<(u64, Option<u64>)>,
    pub(super) body: Incoming,
    pub(super) connection: tokio::task::JoinHandle<()>,
}

pub(super) async fn request(
    target: &Target,
    config: &Arc<rustls::ClientConfig>,
    extra: &[(header::HeaderName, HeaderValue)],
) -> Result<Raw, TransportError> {
    let connector = tokio_rustls::TlsConnector::from(Arc::clone(config));
    let name = ServerName::try_from(target.host.clone())
        .map_err(|_| TransportError::InvalidUrl(format!("{}: invalid name", target.host)))?;
    let addrs: Vec<_> = tokio::net::lookup_host((target.host.as_str(), target.port))
        .await?
        .map(canonical)
        .collect();
    if addrs.is_empty() {
        return Err(TransportError::InvalidUrl(format!(
            "{}: does not resolve",
            target.host
        )));
    }
    let tls = tokio::time::timeout(CONNECT_TIMEOUT, async {
        let tcp = first_to_connect(&target.host, addrs, |addr| {
            Box::pin(async move { Ok(tokio::net::TcpStream::connect(addr).await?) })
        })
        .await?;
        Ok::<_, TransportError>(connector.connect(name, tcp).await?)
    })
    .await
    .map_err(|_| TransportError::Timeout("TLS connection with the download server"))??;
    let h2 = tls.get_ref().1.alpn_protocol() == Some(b"h2");
    let io = TokioIo::new(tls);
    let build = |uri: String| {
        let mut builder = Request::builder().method(Method::GET).uri(uri);
        for (name, value) in extra {
            builder = builder.header(name, value);
        }
        builder
    };
    let protocol = |what: &str, err: &dyn std::fmt::Display| {
        TransportError::Protocol(format!("{what}: {err}"))
    };
    let (response, connection) = if h2 {
        let (mut sender, connection) =
            hyper::client::conn::http2::handshake(TokioExecutor::new(), io)
                .await
                .map_err(|err| protocol("HTTP/2", &err))?;
        let connection = tokio::spawn(async move {
            let _ = connection.await;
        });
        let request = build(target.url())
            .body(Empty::<Bytes>::new())
            .map_err(|err| protocol("request", &err))?;
        let response = sender
            .send_request(request)
            .await
            .map_err(|err| protocol("HTTP/2", &err))?;
        (response, connection)
    } else {
        let (mut sender, connection) = hyper::client::conn::http1::handshake(io)
            .await
            .map_err(|err| protocol("HTTP/1.1", &err))?;
        let connection = tokio::spawn(async move {
            let _ = connection.await;
        });
        let request = build(target.path.clone())
            .header(header::HOST, &target.authority)
            .body(Empty::<Bytes>::new())
            .map_err(|err| protocol("request", &err))?;
        let response = sender
            .send_request(request)
            .await
            .map_err(|err| protocol("HTTP/1.1", &err))?;
        (response, connection)
    };
    let headers = response.headers();
    let text = |name: header::HeaderName| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    let location = text(header::LOCATION);
    let content_length = text(header::CONTENT_LENGTH).and_then(|value| value.trim().parse().ok());
    let range = text(header::CONTENT_RANGE).and_then(|value| content_range(&value));
    Ok(Raw {
        status: response.status(),
        location,
        content_length,
        range,
        body: response.into_body(),
        connection,
    })
}
