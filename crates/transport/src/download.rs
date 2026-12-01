use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderValue, StatusCode, header};
use http_body_util::BodyExt;
use hyper::body::Incoming;

use crate::TransportError;
use crate::tls::{self, ServerTrust};

mod request;
mod target;

use request::request;
use target::Target;

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

pub const RESPONSE_TIMEOUT: Duration = Duration::from_secs(20);

pub const IDLE_TIMEOUT: Duration = Duration::from_secs(30);

pub const MAX_REDIRECTS: usize = 5;

#[derive(Debug)]
pub struct Response {
    pub status: StatusCode,
    pub url: String,
    pub content_length: Option<u64>,
    pub range: Option<(u64, Option<u64>)>,
    body: Incoming,
    connection: tokio::task::JoinHandle<()>,
}

impl Drop for Response {
    fn drop(&mut self) {
        self.connection.abort();
    }
}

impl Response {
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, TransportError> {
        loop {
            let frame = tokio::time::timeout(IDLE_TIMEOUT, self.body.frame())
                .await
                .map_err(|_| TransportError::Timeout("download data"))?;
            match frame {
                None => return Ok(None),
                Some(Err(err)) => {
                    return Err(TransportError::Protocol(format!("download body: {err}")));
                }
                Some(Ok(frame)) => {
                    if let Ok(data) = frame.into_data()
                        && !data.is_empty()
                    {
                        return Ok(Some(data));
                    }
                }
            }
        }
    }
}

pub async fn get(
    url: &str,
    headers: &[(&'static str, String)],
    from: u64,
) -> Result<Response, TransportError> {
    let trust = ServerTrust::system_roots()?;
    get_with(url, &trust, headers, from).await
}

pub async fn get_with(
    url: &str,
    trust: &ServerTrust,
    headers: &[(&'static str, String)],
    from: u64,
) -> Result<Response, TransportError> {
    let mut extra = Vec::with_capacity(headers.len() + 1);
    for (name, value) in headers {
        let invalid = || TransportError::Protocol(format!("invalid header {name}"));
        let key = header::HeaderName::from_bytes(name.as_bytes()).map_err(|_| invalid())?;
        let value = HeaderValue::from_str(value).map_err(|_| invalid())?;
        extra.push((key, value));
    }
    if from > 0 {
        let value = HeaderValue::from_str(&format!("bytes={from}-"))
            .map_err(|_| TransportError::Protocol("invalid range".to_owned()))?;
        extra.push((header::RANGE, value));
    }
    let config = Arc::new(tls::server_client_config_with(
        trust,
        &[b"h2", b"http/1.1"],
    )?);
    let mut target = Target::parse(url)?;
    for _ in 0..=MAX_REDIRECTS {
        let response = tokio::time::timeout(
            CONNECT_TIMEOUT + RESPONSE_TIMEOUT,
            request(&target, &config, &extra),
        )
        .await
        .map_err(|_| TransportError::Timeout("response from the download server"))??;
        let status = response.status;
        if status.is_redirection() && status != StatusCode::NOT_MODIFIED {
            let location = response.location.as_deref().ok_or_else(|| {
                TransportError::Protocol(format!("redirect {status} without Location"))
            })?;
            target = target.join(location)?;
            continue;
        }
        return Ok(Response {
            status,
            url: target.url(),
            content_length: response.content_length,
            range: response.range,
            body: response.body,
            connection: response.connection,
        });
    }
    Err(TransportError::Protocol(format!(
        "more than {MAX_REDIRECTS} redirects"
    )))
}

#[cfg(test)]
mod tests;
