use http::StatusCode;
use tracing::info;

use coroom_transport::proto::api::{AdminUser, CreateUser, SetPassword, UpdateUser};

use crate::ServerState;
use crate::api::{
    Handled, as_u64, bad_request, body, created, db_error, empty, fail, hash, id, not_found, ok,
    user_dto, validate_new_user,
};
use crate::auth;
use crate::db::{AdminUserRow, DbError, SessionRow};
use crate::routes::{Request, Response};

fn no_such_user() -> Response {
    not_found("not_found", "that user does not exist")
}

fn admin_user_dto(state: &ServerState, row: AdminUserRow) -> AdminUser {
    AdminUser {
        id: as_u64(row.user.id),
        online: state.hub.is_online(row.user.id),
        username: row.user.username,
        display_name: row.user.display_name,
        is_admin: row.user.is_admin,
        disabled: row.user.disabled,
        created_at: row.user.created_at,
        devices: as_u64(row.devices),
        last_seen_at: row.last_seen_at,
        avatar: row.user.avatar,
    }
}

async fn admin_user(state: &ServerState, id: i64) -> Result<AdminUser, Response> {
    let rows = state.db.list_users().await.map_err(db_error)?;
    rows.into_iter()
        .find(|row| row.user.id == id)
        .map(|row| admin_user_dto(state, row))
        .ok_or_else(no_such_user)
}

pub(super) async fn users(state: &ServerState) -> Handled {
    let rows = state.db.list_users().await.map_err(db_error)?;
    let users: Vec<AdminUser> = rows
        .into_iter()
        .map(|row| admin_user_dto(state, row))
        .collect();
    ok(&serde_json::json!({ "users": users }))
}

pub(super) async fn create_user(state: &ServerState, request: &Request) -> Handled {
    let create: CreateUser = body(request)?;
    let (username, display_name) = validate_new_user(
        &create.username,
        create.display_name.as_deref(),
        &create.password,
    )?;
    let hash = hash(create.password).await?;
    let user = state
        .db
        .create_user(&username, &display_name, &hash, create.is_admin)
        .await
        .map_err(|err| match err {
            DbError::Conflict(_) => fail(
                StatusCode::CONFLICT,
                "username_taken",
                format!("the username \"{username}\" already exists"),
            ),
            other => db_error(other),
        })?;
    info!(user = user.id, "user created by the administrator");
    created(&user_dto(&user))
}

pub(super) async fn update_user(
    state: &ServerState,
    request: &Request,
    admin: &SessionRow,
    segment: &str,
) -> Handled {
    let user_id = id(segment)?;
    let update: UpdateUser = body(request)?;
    let display_name = match update.display_name.as_deref() {
        Some(name) => Some(auth::validate_display_name(name).map_err(bad_request)?),
        None => None,
    };
    let target = state
        .db
        .user_by_id(user_id)
        .await
        .map_err(db_error)?
        .ok_or_else(no_such_user)?;
    let disables = update.disabled == Some(true);
    if user_id == admin.user.id && disables {
        return Err(bad_request("you cannot disable your own account"));
    }
    let loses_admin =
        target.is_admin && !target.disabled && (update.is_admin == Some(false) || disables);
    if loses_admin && state.db.count_active_admins().await.map_err(db_error)? <= 1 {
        return Err(fail(
            StatusCode::CONFLICT,
            "last_admin",
            "this is the last enabled administrator: appoint another one first",
        ));
    }
    state
        .db
        .update_user(
            user_id,
            display_name.as_deref(),
            update.is_admin,
            update.disabled,
        )
        .await
        .map_err(db_error)?;
    if disables {
        state
            .db
            .delete_user_sessions(user_id)
            .await
            .map_err(db_error)?;
        state.hub.disconnect_user(user_id);
    }
    ok(&admin_user(state, user_id).await?)
}

pub(super) async fn delete_user(state: &ServerState, admin: &SessionRow, segment: &str) -> Handled {
    let user_id = id(segment)?;
    if user_id == admin.user.id {
        return Err(bad_request("you cannot delete your own account"));
    }
    if !state.db.delete_user(user_id).await.map_err(db_error)? {
        return Err(no_such_user());
    }
    state.hub.disconnect_user(user_id);
    info!(user = user_id, "user deleted by an administrator");
    empty()
}

pub(super) async fn set_password(state: &ServerState, request: &Request, segment: &str) -> Handled {
    let user_id = id(segment)?;
    let set: SetPassword = body(request)?;
    auth::validate_password(&set.password).map_err(bad_request)?;
    let hash = hash(set.password).await?;
    state
        .db
        .set_password(user_id, &hash)
        .await
        .map_err(db_error)?;
    state.hub.disconnect_user(user_id);
    empty()
}

pub(super) async fn delete_avatar(state: &ServerState, segment: &str) -> Handled {
    let user_id = id(segment)?;
    if state.db.delete_avatar(user_id).await.map_err(db_error)? {
        info!(user = user_id, "avatar removed by an administrator");
        state.hub.avatar_changed(user_id).await;
    }
    ok(&admin_user(state, user_id).await?)
}
