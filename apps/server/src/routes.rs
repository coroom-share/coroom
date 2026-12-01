mod response;

use std::net::IpAddr;

use bytes::Bytes;
use http::{HeaderMap, Method, StatusCode, header};
use serde::Serialize;

use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::api::{API_PREFIX, AVATAR_MAX_BYTES};

use crate::ServerState;
use crate::clock;

pub use response::{API_HEADERS, HSTS, Response};

pub const SERVER_NAME: &str = "coroom-server";

pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const CONTENT_TYPE_JSON: &str = "application/json";

pub const MAX_BODY: usize = 64 * 1024;

pub fn body_limit(method: &Method, path: &str, headers: &HeaderMap) -> usize {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("Bearer "));
    let avatar = path
        .strip_prefix(API_PREFIX)
        .map(|rest| rest.trim_end_matches('/'))
        == Some("/me/avatar");
    if bearer && method == Method::PUT && avatar {
        AVATAR_MAX_BYTES
    } else {
        MAX_BODY
    }
}

#[derive(Debug, Clone)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub query: Option<String>,
    pub authorization: Option<String>,
    pub if_none_match: Option<String>,
    pub body: Bytes,
    pub remote: IpAddr,
}

impl Request {
    pub fn get(path: &str) -> Self {
        Self {
            method: Method::GET,
            path: path.to_owned(),
            query: None,
            authorization: None,
            if_none_match: None,
            body: Bytes::new(),
            remote: IpAddr::from([127, 0, 0, 1]),
        }
    }

    pub(crate) fn from_parts(parts: &http::request::Parts, body: Bytes, remote: IpAddr) -> Self {
        let text = |name| {
            parts
                .headers
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        Self {
            method: parts.method.clone(),
            path: parts.uri.path().to_owned(),
            query: parts.uri.query().map(str::to_owned),
            authorization: text(header::AUTHORIZATION),
            if_none_match: text(header::IF_NONE_MATCH),
            body,
            remote: remote.to_canonical(),
        }
    }

    pub fn query_param(&self, name: &str) -> Option<&str> {
        self.query.as_deref()?.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key == name).then_some(value)
        })
    }
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    udp_reachable: Option<bool>,
    udp_checked_at: Option<String>,
    users: u64,
    rooms: usize,
    relay_bytes: u64,
    relay_bytes_today: u64,
    relay_rooms: Vec<u64>,
}

#[derive(Serialize)]
struct Version {
    name: &'static str,
    version: &'static str,
    protocol: u16,
    source: String,
}

pub(crate) async fn dispatch(state: &ServerState, request: Request) -> Response {
    let path = request.path.clone();
    if let Some(rest) = path.strip_prefix(API_PREFIX)
        && (rest.is_empty() || rest.starts_with('/'))
    {
        return crate::api::handle(state, &request, rest).await;
    }
    if path == "/admin" || path.starts_with("/admin/") {
        return crate::admin::static_file(&request);
    }
    match (&request.method, path.as_str()) {
        (&Method::GET, "/health") => Response::json(StatusCode::OK, &health(state).await),
        (&Method::GET, "/version") => Response::json(
            StatusCode::OK,
            &Version {
                name: SERVER_NAME,
                version: SERVER_VERSION,
                protocol: PROTOCOL_VERSION,
                source: state.config.source_url.clone(),
            },
        ),
        (&Method::GET, "/") => Response {
            status: StatusCode::SEE_OTHER,
            content_type: "text/plain; charset=utf-8",
            headers: vec![("location", "/admin/"), HSTS],
            etag: None,
            body: b"/admin/".to_vec(),
        },
        _ => Response::not_found(),
    }
}

async fn health(state: &ServerState) -> Health {
    let (udp_reachable, udp_checked_at) = state.udp.get();
    let today = clock::day_of(clock::now());
    let stored = state.db.usage_total_day(today).await.unwrap_or(0);
    Health {
        status: "ok",
        udp_reachable,
        udp_checked_at: udp_checked_at.map(clock::rfc3339),
        users: state.db.count_users().await.unwrap_or(0),
        rooms: state.hub.rooms(),
        relay_bytes: state.relay.total_bytes(),
        relay_bytes_today: stored + state.quota.pending_today(),
        relay_rooms: state.relay.room_bytes(),
    }
}
