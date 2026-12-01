use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderValue, Method, StatusCode, header};
use tokio::sync::Mutex;

use coroom_proto::api::ApiError;

use crate::TransportError;
use crate::signal::ServerUrl;
use crate::tls::ServerTrust;

mod account;
mod http3;
mod probe;
mod request;
mod social;
mod tcp;

use http3::H3Conn;

pub const H3_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

pub const H3_REQUEST_TIMEOUT: Duration = Duration::from_secs(8);

pub const TCP_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

const MAX_RESPONSE: usize = 1024 * 1024;

const JSON: &str = "application/json";

type Payload = Option<(Vec<u8>, &'static str)>;

pub struct ApiClient {
    url: ServerUrl,
    trust: ServerTrust,
    tcp_port: u16,
    token: Option<String>,
    headers: Vec<(header::HeaderName, HeaderValue)>,
    h3: Mutex<Option<H3Conn>>,
    h3_opened: AtomicU32,
    tcp_only: AtomicBool,
}

impl std::fmt::Debug for ApiClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiClient")
            .field("server", &self.url.authority)
            .field("tcp_port", &self.tcp_port)
            .field("authenticated", &self.token.is_some())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerProbe {
    pub name: String,
    pub version: String,
    pub protocol: u16,
    pub http3: bool,
    pub udp_reachable: Option<bool>,
    pub fingerprint: String,
    pub untrusted: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RawResponse {
    pub status: StatusCode,
    pub body: Bytes,
    pub http3: bool,
}

fn protocol(what: impl std::fmt::Display) -> TransportError {
    TransportError::Protocol(what.to_string())
}

impl ApiClient {
    pub fn new(server_url: &str, trust: ServerTrust) -> Result<Self, TransportError> {
        let url = ServerUrl::parse(server_url)?;
        Ok(Self {
            tcp_port: url.port,
            url,
            trust,
            token: None,
            headers: Vec::new(),
            h3: Mutex::new(None),
            h3_opened: AtomicU32::new(0),
            tcp_only: AtomicBool::new(false),
        })
    }

    pub fn with_header(mut self, name: &'static str, value: &str) -> Result<Self, TransportError> {
        let invalid = || protocol(format!("invalid header {name}"));
        let key = header::HeaderName::from_bytes(name.as_bytes()).map_err(|_| invalid())?;
        let value = HeaderValue::from_str(value).map_err(|_| invalid())?;
        self.headers.push((key, value));
        Ok(self)
    }

    pub async fn get(&self, path: &str) -> Result<RawResponse, TransportError> {
        self.send(Method::GET, path, None).await
    }

    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    pub fn with_tcp_port(mut self, port: u16) -> Self {
        self.tcp_port = port;
        self
    }

    pub fn tcp_only(self) -> Self {
        self.tcp_only.store(true, Ordering::Relaxed);
        self
    }

    pub fn host(&self) -> &str {
        &self.url.host
    }

    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub fn h3_connections(&self) -> u32 {
        self.h3_opened.load(Ordering::Relaxed)
    }
}

fn success(response: RawResponse) -> Result<RawResponse, TransportError> {
    if response.status.is_success() {
        return Ok(response);
    }
    let error: ApiError = serde_json::from_slice(&response.body).unwrap_or(ApiError {
        error: "http".to_owned(),
        message: format!("the server answered {}", response.status),
    });
    Err(TransportError::Api {
        status: response.status.as_u16(),
        code: error.error,
        message: error.message,
    })
}

#[cfg(test)]
mod tests;
