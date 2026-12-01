use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use bytes::{Buf, Bytes};
use http::Method;
use quinn::crypto::rustls::QuicClientConfig;

use coroom_proto::Alpn;

use super::{ApiClient, H3_CONNECT_TIMEOUT, MAX_RESPONSE, Payload, RawResponse, protocol};
use crate::TransportError;
use crate::eyeballs::first_to_connect;

type H3Send = h3::client::SendRequest<h3_quinn::OpenStreams, Bytes>;

pub(super) struct H3Conn {
    endpoint: quinn::Endpoint,
    connection: quinn::Connection,
    send: H3Send,
    driver: tokio::task::JoinHandle<()>,
}

impl Drop for H3Conn {
    fn drop(&mut self) {
        self.connection.close(quinn::VarInt::from_u32(0), b"fin");
        self.driver.abort();
        self.endpoint.close(quinn::VarInt::from_u32(0), b"fin");
    }
}

fn h3_error(err: impl std::fmt::Display) -> TransportError {
    protocol(format!("HTTP/3: {err}"))
}

impl ApiClient {
    async fn connect_h3(&self) -> Result<H3Conn, TransportError> {
        let crypto = Arc::new(
            QuicClientConfig::try_from(self.client_config(&[Alpn::Http3.as_bytes()])?)
                .map_err(|err| TransportError::Tls(err.to_string()))?,
        );
        let addrs = self.resolve(self.url.port).await?;
        let host = self.url.host.as_str();
        let (endpoint, connection) = first_to_connect(host, addrs, |addr| {
            let crypto = Arc::clone(&crypto);
            Box::pin(async move {
                let local: SocketAddr = if addr.is_ipv6() {
                    "[::]:0".parse().map_err(protocol)?
                } else {
                    "0.0.0.0:0".parse().map_err(protocol)?
                };
                let endpoint = quinn::Endpoint::client(local)?;
                let config =
                    quinn::ClientConfig::new(crypto as Arc<dyn quinn::crypto::ClientConfig>);
                let connecting = endpoint.connect_with(config, addr, host)?;
                match tokio::time::timeout(H3_CONNECT_TIMEOUT, connecting).await {
                    Ok(Ok(connection)) => Ok((endpoint, connection)),
                    Ok(Err(err)) => Err(err.into()),
                    Err(_) => Err(TransportError::Timeout("HTTP/3 handshake with the server")),
                }
            })
        })
        .await?;
        let (mut driver, send) = h3::client::new(h3_quinn::Connection::new(connection.clone()))
            .await
            .map_err(h3_error)?;
        let driver = tokio::spawn(async move {
            let _ = std::future::poll_fn(|cx| driver.poll_close(cx)).await;
        });
        Ok(H3Conn {
            endpoint,
            connection,
            send,
            driver,
        })
    }

    pub(super) async fn call_h3(
        &self,
        method: &Method,
        path: &str,
        body: &Payload,
    ) -> Result<RawResponse, TransportError> {
        let mut guard = self.h3.lock().await;
        let reuse = guard
            .as_ref()
            .is_some_and(|conn| conn.connection.close_reason().is_none());
        if !reuse {
            *guard = Some(self.connect_h3().await?);
            self.h3_opened.fetch_add(1, Ordering::Relaxed);
        }
        let Some(conn) = guard.as_ref() else {
            return Err(TransportError::Closed);
        };
        let mut send = conn.send.clone();
        drop(guard);
        let request = self
            .request(method, self.uri(path), body.as_ref().map(|(_, kind)| *kind))?
            .body(())
            .map_err(protocol)?;
        let mut stream = send.send_request(request).await.map_err(h3_error)?;
        if let Some((body, _)) = body {
            stream
                .send_data(Bytes::from(body.clone()))
                .await
                .map_err(h3_error)?;
        }
        stream.finish().await.map_err(h3_error)?;
        let response = stream.recv_response().await.map_err(h3_error)?;
        let mut out = Vec::new();
        while let Some(mut chunk) = stream.recv_data().await.map_err(h3_error)? {
            while chunk.has_remaining() {
                let part = chunk.chunk();
                if out.len() + part.len() > MAX_RESPONSE {
                    return Err(protocol("response too large"));
                }
                out.extend_from_slice(part);
                let len = part.len();
                chunk.advance(len);
            }
        }
        Ok(RawResponse {
            status: response.status(),
            body: Bytes::from(out),
            http3: true,
        })
    }
}
