use std::collections::BTreeMap;

use http::StatusCode;
use tracing::info;

use coroom_transport::proto::api::{DayUsage, Devices, Me, RedeemRequest, Usage};

use super::reply::{
    Handled, as_u64, body, created, db_error, empty, fail, id, not_found, ok, too_many,
};
use super::session::{device_dto, hash, session, user_dto, validate_new_user};
use crate::ServerState;
use crate::auth;
use crate::clock;
use crate::config::Registration;
use crate::db::DbError;
use crate::routes::Request;

pub(super) async fn me(state: &ServerState, request: &Request) -> Handled {
    let session = session(state, request).await?;
    ok(&Me {
        user: user_dto(&session.user),
        device: session.device.as_ref().map(device_dto),
        expires_at: session.expires_at,
    })
}

pub(super) async fn devices(state: &ServerState, request: &Request) -> Handled {
    let session = session(state, request).await?;
    let devices = state.db.devices(session.user.id).await.map_err(db_error)?;
    ok(&Devices {
        current: session.device.as_ref().map(|device| as_u64(device.id)),
        devices: devices.iter().map(device_dto).collect(),
    })
}

pub(super) async fn delete_device(
    state: &ServerState,
    request: &Request,
    segment: &str,
) -> Handled {
    let session = session(state, request).await?;
    let device = id(segment)?;
    let deleted = state
        .db
        .delete_device(session.user.id, device)
        .await
        .map_err(db_error)?;
    if !deleted {
        return Err(not_found(
            "device_not_found",
            "that device is not on your account",
        ));
    }
    empty()
}

pub(super) async fn redeem(state: &ServerState, request: &Request) -> Handled {
    if state.config.registration == Registration::Admin {
        return Err(fail(
            StatusCode::FORBIDDEN,
            "invitations_disabled",
            "this server does not use invitations: ask the administrator for an account",
        ));
    }
    let redeem: RedeemRequest = body(request)?;
    if state.auth.limited_ip(request.remote) {
        return Err(too_many());
    }
    let (username, display_name) = validate_new_user(
        &redeem.username,
        redeem.display_name.as_deref(),
        &redeem.password,
    )?;
    let password_hash = hash(redeem.password).await?;
    let code_hash = auth::invitation_hash(&redeem.code);
    let user = state
        .db
        .redeem_invitation(&code_hash, &username, &display_name, &password_hash)
        .await
        .map_err(|err| match err {
            DbError::NotFound(_) => {
                state.auth.failed_ip(request.remote);
                not_found(
                    "invalid_invitation",
                    "the invitation code is not valid, has expired or was already used",
                )
            }
            DbError::Conflict(_) => fail(
                StatusCode::CONFLICT,
                "username_taken",
                format!("the username \"{username}\" already exists; choose another"),
            ),
            other => db_error(other),
        })?;
    info!(user = user.id, "invitation redeemed");
    created(&user_dto(&user))
}

pub(super) async fn usage(state: &ServerState, request: &Request) -> Handled {
    let session = session(state, request).await?;
    let user = session.user.id;
    let today = clock::day_of(clock::now());
    let (first, last) = clock::month_range(today);
    let mut days: BTreeMap<i64, u64> = state
        .db
        .usage_days(user, first, last)
        .await
        .map_err(db_error)?
        .into_iter()
        .collect();
    for (day, bytes) in state.quota.pending_of(user) {
        if (first..=last).contains(&day) {
            *days.entry(day).or_insert(0) += bytes;
        }
    }
    ok(&Usage {
        month: clock::month_label(today),
        bytes: days.values().sum(),
        quota_bytes: state.quota.quota_bytes(),
        relay_enabled: state.config.relay_enabled,
        days: days
            .into_iter()
            .map(|(day, bytes)| DayUsage {
                day: clock::day_label(day),
                bytes,
            })
            .collect(),
    })
}
