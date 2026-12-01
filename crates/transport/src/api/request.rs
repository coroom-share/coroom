use std::net::SocketAddr;
use std::sync::atomic::Ordering;

use http::{HeaderValue, Method, Request, header};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tracing::debug;

use coroom_proto::api::API_PREFIX;

use super::{
    ApiClient, H3_REQUEST_TIMEOUT, JSON, Payload, REQUEST_TIMEOUT, RawResponse, protocol, success,
};
use crate::TransportError;
use crate::quic::canonical;
use crate::tls::{self, ServerTrust};

impl ApiClient {
    pub(super) async fn resolve(&self, port: u16) -> Result<Vec<SocketAddr>, TransportError> {
        let addrs: Vec<SocketAddr> = tokio::net::lookup_host((self.url.host.as_str(), port))
            .await?
            .map(canonical)
            .collect();
        if addrs.is_empty() {
            return Err(TransportError::InvalidUrl(format!(
                "{}: does not resolve",
                self.url.host
            )));
        }
        Ok(addrs)
    }

    pub(super) fn client_config(
        &self,
        alpns: &[&[u8]],
    ) -> Result<rustls::ClientConfig, TransportError> {
        match &self.trust {
            ServerTrust::Inspect(inspection) => tls::inspecting_client_config(inspection, alpns),
            trust => tls::server_client_config_with(trust, alpns),
        }
    }

    pub(super) fn uri(&self, target: &str) -> String {
        format!("https://{}{target}", self.url.authority)
    }

    pub(super) fn request(
        &self,
        method: &Method,
        uri: String,
        content_type: Option<&'static str>,
    ) -> Result<http::request::Builder, TransportError> {
        let mut builder = Request::builder().method(method.clone()).uri(uri);
        for (name, value) in &self.headers {
            builder = builder.header(name, value);
        }
        if let Some(content_type) = content_type {
            builder = builder.header(header::CONTENT_TYPE, content_type);
        }
        if let Some(token) = &self.token {
            if matches!(self.trust, ServerTrust::Inspect(_)) {
                return Err(TransportError::Tls(
                    "credentials are not sent to an untrusted server".to_owned(),
                ));
            }
            let value = HeaderValue::from_str(&format!("Bearer {token}"))
                .map_err(|_| protocol("invalid session token"))?;
            builder = builder.header(header::AUTHORIZATION, value);
        }
        Ok(builder)
    }

    pub async fn raw(
        &self,
        method: Method,
        path: &str,
        body: Option<Vec<u8>>,
    ) -> Result<RawResponse, TransportError> {
        self.send(
            method,
            &format!("{API_PREFIX}{path}"),
            body.map(|body| (body, JSON)),
        )
        .await
    }

    pub(super) async fn send(
        &self,
        method: Method,
        path: &str,
        body: Payload,
    ) -> Result<RawResponse, TransportError> {
        if !self.tcp_only.load(Ordering::Relaxed) {
            match tokio::time::timeout(H3_REQUEST_TIMEOUT, self.call_h3(&method, path, &body)).await
            {
                Ok(Ok(response)) => return Ok(response),
                Ok(Err(err)) => {
                    debug!(error = %err, "HTTP/3 unavailable; using the TCP fallback");
                }
                Err(_) => debug!("HTTP/3 did not answer; using the TCP fallback"),
            }
            *self.h3.lock().await = None;
            self.tcp_only.store(true, Ordering::Relaxed);
        }
        tokio::time::timeout(REQUEST_TIMEOUT, self.call_tcp(&method, path, &body))
            .await
            .map_err(|_| TransportError::Timeout("response from the server API"))?
    }

    pub async fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&(impl Serialize + ?Sized)>,
    ) -> Result<T, TransportError> {
        let body = body
            .map(serde_json::to_vec)
            .transpose()
            .map_err(|err| protocol(format!("JSON: {err}")))?;
        let response = success(self.raw(method, path, body).await?)?;
        let body: &[u8] = if response.body.is_empty() {
            b"null"
        } else {
            &response.body
        };
        serde_json::from_slice(body)
            .map_err(|err| protocol(format!("invalid JSON response: {err}")))
    }
}
