use http::StatusCode;
use serde::Serialize;

use coroom_transport::proto::api::ApiError;

use super::CONTENT_TYPE_JSON;

#[derive(Debug, Clone)]
pub struct Response {
    pub status: StatusCode,
    pub content_type: &'static str,
    pub headers: Vec<(&'static str, &'static str)>,
    pub etag: Option<String>,
    pub body: Vec<u8>,
}

pub const HSTS: (&str, &str) = ("strict-transport-security", "max-age=31536000");

pub const API_HEADERS: &[(&str, &str)] = &[
    ("cache-control", "no-store"),
    ("x-content-type-options", "nosniff"),
    (
        "content-security-policy",
        "default-src 'none'; frame-ancestors 'none'",
    ),
    ("x-frame-options", "DENY"),
    ("referrer-policy", "no-referrer"),
    HSTS,
];

impl Response {
    pub fn json<T: Serialize + ?Sized>(status: StatusCode, body: &T) -> Self {
        let (status, body) = match serde_json::to_vec(body) {
            Ok(bytes) => (status, bytes),
            Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, b"{}".to_vec()),
        };
        Self {
            status,
            content_type: CONTENT_TYPE_JSON,
            headers: API_HEADERS.to_vec(),
            etag: None,
            body,
        }
    }

    pub fn error(status: StatusCode, code: &str, message: impl Into<String>) -> Self {
        Self::json(
            status,
            &ApiError {
                error: code.to_owned(),
                message: message.into(),
            },
        )
    }

    pub fn not_found() -> Self {
        Self::error(
            StatusCode::NOT_FOUND,
            "not_found",
            "that route does not exist on this server",
        )
    }

    pub(crate) fn too_large() -> Self {
        Self::error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            "the request is too large",
        )
    }

    pub(crate) fn timeout() -> Self {
        Self::error(
            StatusCode::REQUEST_TIMEOUT,
            "timeout",
            "the request took too long to arrive",
        )
    }
}
