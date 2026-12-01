use http::StatusCode;

use coroom_transport::crypto::sha256_fingerprint;
use coroom_transport::proto::api::{Device, Friend, User};
use coroom_transport::proto::signal::Activity;

use super::reply::{as_u64, bad_request, db_error, fail, internal};
use crate::ServerState;
use crate::auth;
use crate::db::{DeviceRow, SessionRow, UserRow};
use crate::routes::{Request, Response};

pub(crate) fn user_dto(user: &UserRow) -> User {
    User {
        id: as_u64(user.id),
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        is_admin: user.is_admin,
        avatar: user.avatar,
    }
}

pub(crate) fn device_dto(device: &DeviceRow) -> Device {
    Device {
        id: as_u64(device.id),
        name: device.name.clone(),
        fingerprint: sha256_fingerprint(&device.public_key),
        created_at: device.created_at,
        last_seen_at: device.last_seen_at,
    }
}

pub(crate) fn friend_dto(state: &ServerState, user: &UserRow, presence: bool) -> Friend {
    Friend {
        id: as_u64(user.id),
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        online: presence && state.hub.is_online(user.id),
        activity: if presence {
            state.hub.activity(user.id)
        } else {
            Activity::Idle
        },
        avatar: user.avatar,
    }
}

pub(crate) async fn session(
    state: &ServerState,
    request: &Request,
) -> Result<SessionRow, Response> {
    let unauthorized = || {
        fail(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "missing or expired session: log in again",
        )
    };
    let token = request
        .authorization
        .as_deref()
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .ok_or_else(unauthorized)?;
    let session = state
        .db
        .session(&auth::token_hash(token))
        .await
        .map_err(db_error)?
        .ok_or_else(unauthorized)?;
    if session.user.disabled {
        return Err(fail(
            StatusCode::FORBIDDEN,
            "disabled",
            "your account is disabled; talk to the server administrator",
        ));
    }
    Ok(session)
}

pub(crate) async fn hash(password: String) -> Result<String, Response> {
    tokio::task::spawn_blocking(move || auth::hash_password(&password))
        .await
        .map_err(internal)?
        .map_err(internal)
}

pub(crate) async fn verify(password: String, phc: Option<String>) -> Result<bool, Response> {
    tokio::task::spawn_blocking(move || match phc {
        Some(phc) => auth::verify_password(&password, &phc),
        None => {
            auth::dummy_verify(&password);
            false
        }
    })
    .await
    .map_err(internal)
}

pub(crate) fn validate_new_user(
    username: &str,
    display_name: Option<&str>,
    password: &str,
) -> Result<(String, String), Response> {
    let username = auth::validate_username(username).map_err(bad_request)?;
    let display_name = match display_name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => auth::validate_display_name(name).map_err(bad_request)?,
        None => username.clone(),
    };
    auth::validate_password(password).map_err(bad_request)?;
    Ok((username, display_name))
}
