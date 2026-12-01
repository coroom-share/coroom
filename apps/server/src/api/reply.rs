use http::StatusCode;
use serde::de::DeserializeOwned;
use tracing::warn;

use crate::db::DbError;
use crate::routes::{Request, Response};

pub(crate) type Handled = Result<Response, Response>;

pub(crate) fn ok<T: serde::Serialize + ?Sized>(body: &T) -> Handled {
    Ok(Response::json(StatusCode::OK, body))
}

pub(crate) fn created<T: serde::Serialize + ?Sized>(body: &T) -> Handled {
    Ok(Response::json(StatusCode::CREATED, body))
}

pub(crate) fn empty() -> Handled {
    ok(&serde_json::json!({}))
}

pub(crate) fn fail(status: StatusCode, code: &str, message: impl Into<String>) -> Response {
    Response::error(status, code, message)
}

pub(crate) fn bad_request(message: impl Into<String>) -> Response {
    fail(StatusCode::BAD_REQUEST, "bad_request", message)
}

pub(crate) fn not_found(code: &str, message: &str) -> Response {
    fail(StatusCode::NOT_FOUND, code, message)
}

pub(crate) fn internal(err: impl std::fmt::Display) -> Response {
    warn!(error = %err, "API internal error");
    fail(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "internal server error; check its log",
    )
}

pub(crate) fn db_error(err: DbError) -> Response {
    match err {
        DbError::Conflict(what) => fail(
            StatusCode::CONFLICT,
            "conflict",
            format!("already exists: {what}"),
        ),
        DbError::NotFound(what) => fail(
            StatusCode::NOT_FOUND,
            "not_found",
            format!("does not exist: {what}"),
        ),
        other => internal(other),
    }
}

pub(crate) fn too_many() -> Response {
    fail(
        StatusCode::TOO_MANY_REQUESTS,
        "too_many_attempts",
        "too many failed attempts; wait a minute and try again",
    )
}

pub(crate) fn slow_down() -> Response {
    fail(
        StatusCode::TOO_MANY_REQUESTS,
        "too_many_requests",
        "too many requests in a row; wait a minute and try again",
    )
}

pub(crate) fn invalid_credentials() -> Response {
    fail(
        StatusCode::UNAUTHORIZED,
        "invalid_credentials",
        "wrong username or password",
    )
}

pub(crate) fn body<T: DeserializeOwned>(request: &Request) -> Result<T, Response> {
    serde_json::from_slice(&request.body)
        .map_err(|err| bad_request(format!("the JSON body is not valid: {err}")))
}

pub(crate) fn id(segment: &str) -> Result<i64, Response> {
    segment
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| bad_request(format!("\"{segment}\" is not an identifier")))
}

pub(crate) fn as_u64(id: i64) -> u64 {
    u64::try_from(id).unwrap_or(0)
}
