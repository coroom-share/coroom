use http::StatusCode;
use tracing::{info, warn};

use coroom_transport::crypto::verify_signature;
use coroom_transport::proto::api::{
    LoginChallenge, LoginComplete, LoginRequest, SessionToken, SetupRequest, SetupStatus,
    challenge_message,
};
use coroom_transport::proto::hex;

use super::reply::{
    Handled, bad_request, body, created, db_error, empty, fail, internal, invalid_credentials, ok,
    too_many,
};
use super::session::{hash, session, user_dto, validate_new_user, verify};
use crate::ServerState;
use crate::auth::{self, CHALLENGE_TTL, SESSION_TTL, WEB_SESSION_TTL};
use crate::clock;
use crate::db::UserRow;
use crate::routes::{Request, SERVER_VERSION};

async fn issue_session(
    state: &ServerState,
    user: &UserRow,
    device: Option<i64>,
    ttl: std::time::Duration,
) -> Handled {
    let (token, token_hash) = auth::new_token().ok_or_else(|| internal("no randomness"))?;
    let expires_at = clock::now() + i64::try_from(ttl.as_secs()).unwrap_or(i64::MAX / 2);
    state
        .db
        .create_session(&token_hash, user.id, device, expires_at)
        .await
        .map_err(db_error)?;
    ok(&SessionToken {
        token,
        expires_at,
        user: user_dto(user),
    })
}

pub(super) async fn setup_status(state: &ServerState) -> Handled {
    ok(&SetupStatus {
        needed: !state.db.has_admin().await.map_err(db_error)?,
        server_host: state.config.public_host.clone(),
        version: SERVER_VERSION.to_owned(),
    })
}

pub(super) async fn setup(state: &ServerState, request: &Request) -> Handled {
    let already = || {
        fail(
            StatusCode::CONFLICT,
            "already_setup",
            "the server already has an administrator: log in",
        )
    };
    if state.db.has_admin().await.map_err(db_error)? {
        return Err(already());
    }
    let setup: SetupRequest = body(request)?;
    let (username, display_name) = validate_new_user(
        &setup.username,
        setup.display_name.as_deref(),
        &setup.password,
    )?;
    let password_hash = hash(setup.password).await?;
    let user = state
        .db
        .create_first_admin(&username, &display_name, &password_hash)
        .await
        .map_err(db_error)?
        .ok_or_else(already)?;
    info!(user = user.id, "first administrator created");
    created(&user_dto(&user))
}

pub(super) async fn login(state: &ServerState, request: &Request) -> Handled {
    let login: LoginRequest = body(request)?;
    if state.auth.limited(&login.username, request.remote) {
        return Err(too_many());
    }
    let user = state
        .db
        .user_by_name(login.username.trim())
        .await
        .map_err(db_error)?;
    let phc = user.as_ref().map(|user| user.password_hash.clone());
    let good = verify(login.password.clone(), phc).await?;
    let Some(user) = user.filter(|user| good && !user.disabled) else {
        state.auth.failed(&login.username, request.remote);
        return Err(invalid_credentials());
    };
    let Some(public_key) = login.public_key.as_deref() else {
        if !user.is_admin {
            return Err(fail(
                StatusCode::FORBIDDEN,
                "device_required",
                "log in from the coroom app (`coroom login`): the web interface is for \
                 administrators only",
            ));
        }
        info!(user = user.id, "web administration session");
        return issue_session(state, &user, None, WEB_SESSION_TTL).await;
    };
    let public_key: [u8; 32] = hex::decode_array(public_key)
        .ok_or_else(|| bad_request("the public key must be Ed25519 in hexadecimal"))?;
    let device_name = auth::clean_device_name(login.device_name.as_deref());
    let (challenge_id, challenge) = state
        .auth
        .issue_challenge(user.id, public_key, device_name)
        .ok_or_else(|| internal("could not create the challenge"))?;
    ok(&LoginChallenge {
        challenge_id,
        challenge: hex::encode(&challenge),
        server_host: state.config.public_host.clone(),
        expires_in: CHALLENGE_TTL.as_secs(),
    })
}

pub(super) async fn login_complete(state: &ServerState, request: &Request) -> Handled {
    let complete: LoginComplete = body(request)?;
    let pending = state
        .auth
        .take_challenge(&complete.challenge_id)
        .ok_or_else(|| {
            fail(
                StatusCode::UNAUTHORIZED,
                "challenge_expired",
                "the login challenge does not exist or has expired; start again",
            )
        })?;
    let signature: [u8; 64] = hex::decode_array(&complete.signature)
        .ok_or_else(|| bad_request("the signature must be Ed25519 in hexadecimal"))?;
    let message = challenge_message(&state.config.public_host, &pending.challenge);
    if verify_signature(&pending.public_key, &message, &signature).is_err() {
        warn!(user = pending.user_id, "invalid device signature");
        return Err(fail(
            StatusCode::UNAUTHORIZED,
            "invalid_signature",
            "the device signature is not valid",
        ));
    }
    let user = state
        .db
        .user_by_id(pending.user_id)
        .await
        .map_err(db_error)?
        .filter(|user| !user.disabled)
        .ok_or_else(invalid_credentials)?;
    let (device, moved_from) = state
        .db
        .upsert_device(user.id, &pending.public_key, &pending.device_name)
        .await
        .map_err(db_error)?;
    match moved_from {
        Some(previous) => info!(
            user = user.id,
            device = device.id,
            previous,
            "device linked (it belonged to another account before)"
        ),
        None => info!(user = user.id, device = device.id, "device linked"),
    }
    issue_session(state, &user, Some(device.id), SESSION_TTL).await
}

pub(super) async fn logout(state: &ServerState, request: &Request) -> Handled {
    let session = session(state, request).await?;
    state
        .db
        .delete_session(session.id)
        .await
        .map_err(db_error)?;
    empty()
}
