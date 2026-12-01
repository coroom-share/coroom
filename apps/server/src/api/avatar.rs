use http::StatusCode;
use tracing::info;

use coroom_transport::proto::api::{AVATAR_CONTENT_TYPE, User};

use super::reply::{Handled, db_error, fail, id, internal, not_found, ok, slow_down};
use super::session::{session, user_dto};
use crate::ServerState;
use crate::auth::Action;
use crate::avatar::{AvatarError, validate};
use crate::db::SessionRow;
use crate::routes::{HSTS, Request, Response};

const AVATAR_HEADERS: &[(&str, &str)] = &[
    ("cache-control", "private, no-cache"),
    ("x-content-type-options", "nosniff"),
    (
        "content-security-policy",
        "default-src 'none'; frame-ancestors 'none'",
    ),
    ("x-frame-options", "DENY"),
    ("referrer-policy", "no-referrer"),
    HSTS,
];

fn avatar_etag(version: u64) -> String {
    format!("\"{version:014x}\"")
}

async fn changer(state: &ServerState, request: &Request) -> Result<SessionRow, Response> {
    let session = session(state, request).await?;
    if !state.auth.allow(Action::AvatarChange, session.user.id) {
        return Err(slow_down());
    }
    Ok(session)
}

pub(super) async fn set_avatar(state: &ServerState, request: &Request) -> Handled {
    let session = changer(state, request).await?;
    let body = request.body.clone();
    let avatar = tokio::task::spawn_blocking(move || validate(&body))
        .await
        .map_err(internal)?
        .map_err(|err| match err {
            AvatarError::TooLarge => {
                fail(StatusCode::PAYLOAD_TOO_LARGE, "too_large", err.to_string())
            }
            other => fail(StatusCode::BAD_REQUEST, "invalid_avatar", other.to_string()),
        })?;
    if session.user.avatar == Some(avatar.version) {
        return ok(&user_dto(&session.user));
    }
    state
        .db
        .set_avatar(session.user.id, &avatar.png, avatar.version)
        .await
        .map_err(db_error)?;
    info!(
        user = session.user.id,
        side = avatar.side,
        bytes = avatar.png.len(),
        "new avatar"
    );
    state.hub.avatar_changed(session.user.id).await;
    ok(&User {
        avatar: Some(avatar.version),
        ..user_dto(&session.user)
    })
}

pub(super) async fn delete_avatar(state: &ServerState, request: &Request) -> Handled {
    let session = changer(state, request).await?;
    if state
        .db
        .delete_avatar(session.user.id)
        .await
        .map_err(db_error)?
    {
        info!(user = session.user.id, "avatar removed");
        state.hub.avatar_changed(session.user.id).await;
    }
    ok(&User {
        avatar: None,
        ..user_dto(&session.user)
    })
}

pub(super) async fn avatar(state: &ServerState, request: &Request, segment: &str) -> Handled {
    session(state, request).await?;
    let user = id(segment)?;
    let Some((version, png)) = state.db.avatar(user).await.map_err(db_error)? else {
        return Err(not_found("no_avatar", "that user has no avatar"));
    };
    let etag = avatar_etag(version);
    let unchanged = request.if_none_match.as_deref().is_some_and(|value| {
        value
            .split(',')
            .map(|tag| tag.trim().trim_start_matches("W/"))
            .any(|tag| tag == etag || tag == "*")
    });
    Ok(Response {
        status: if unchanged {
            StatusCode::NOT_MODIFIED
        } else {
            StatusCode::OK
        },
        content_type: AVATAR_CONTENT_TYPE,
        headers: AVATAR_HEADERS.to_vec(),
        etag: Some(etag),
        body: if unchanged { Vec::new() } else { png },
    })
}
