use std::sync::Arc;

use bytes::Bytes;
use http::{Method, header};
use http_body_util::{BodyExt, Full};
use hyper_util::rt::{TokioExecutor, TokioIo};
use rustls::pki_types::ServerName;

use super::{ApiClient, MAX_RESPONSE, Payload, RawResponse, TCP_CONNECT_TIMEOUT, protocol};
use crate::TransportError;
use crate::eyeballs::first_to_connect;

impl ApiClient {
    pub(super) async fn call_tcp(
        &self,
        method: &Method,
        path: &str,
        body: &Payload,
    ) -> Result<RawResponse, TransportError> {
        let config = self.client_config(&[b"h2", b"http/1.1"])?;
        let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
        let name = ServerName::try_from(self.url.host.clone())
            .map_err(|_| TransportError::InvalidUrl(format!("{}: invalid name", self.url.host)))?;
        let addrs = self.resolve(self.tcp_port).await?;
        let tls = tokio::time::timeout(TCP_CONNECT_TIMEOUT, async {
            let tcp = first_to_connect(&self.url.host, addrs, |addr| {
                Box::pin(async move { Ok(tokio::net::TcpStream::connect(addr).await?) })
            })
            .await?;
            Ok::<_, TransportError>(connector.connect(name, tcp).await?)
        })
        .await
        .map_err(|_| TransportError::Timeout("TLS connection with the server"))??;
        let h2 = tls.get_ref().1.alpn_protocol() == Some(b"h2");
        let io = TokioIo::new(tls);
        let content_type = body.as_ref().map(|(_, kind)| *kind);
        let payload = Full::new(Bytes::from(
            body.as_ref()
                .map(|(bytes, _)| bytes.clone())
                .unwrap_or_default(),
        ));
        let response = if h2 {
            let (mut sender, connection) =
                hyper::client::conn::http2::handshake(TokioExecutor::new(), io)
                    .await
                    .map_err(|err| protocol(format!("HTTP/2: {err}")))?;
            tokio::spawn(connection);
            let request = self
                .request(method, self.uri(path), content_type)?
                .body(payload)
                .map_err(protocol)?;
            sender
                .send_request(request)
                .await
                .map_err(|err| protocol(format!("HTTP/2: {err}")))?
        } else {
            let (mut sender, connection) = hyper::client::conn::http1::handshake(io)
                .await
                .map_err(|err| protocol(format!("HTTP/1.1: {err}")))?;
            tokio::spawn(connection);
            let request = self
                .request(method, path.to_owned(), content_type)?
                .header(header::HOST, &self.url.authority)
                .body(payload)
                .map_err(protocol)?;
            sender
                .send_request(request)
                .await
                .map_err(|err| protocol(format!("HTTP/1.1: {err}")))?
        };
        let status = response.status();
        let bytes = http_body_util::Limited::new(response.into_body(), MAX_RESPONSE)
            .collect()
            .await
            .map_err(|err| protocol(format!("response body: {err}")))?
            .to_bytes();
        Ok(RawResponse {
            status,
            body: bytes,
            http3: false,
        })
    }
}
