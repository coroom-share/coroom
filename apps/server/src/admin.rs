mod invitations;
mod status;
#[cfg(test)]
mod tests;
mod users;

use http::{Method, StatusCode};

use crate::ServerState;
use crate::api::{Handled, fail, session};
use crate::db::SessionRow;
use crate::routes::{HSTS, Request, Response};

const INDEX_HTML: &str = include_str!("../static/admin/index.html");
const ADMIN_CSS: &str = include_str!("../static/admin/admin.css");
const ADMIN_JS: &str = include_str!("../static/admin/admin.js");
const ADMIN_VIEWS_CSS: &str = include_str!("../static/admin/admin-views.css");
const ADMIN_USERS_JS: &str = include_str!("../static/admin/admin-users.js");
const ADMIN_PANELS_JS: &str = include_str!("../static/admin/admin-panels.js");

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";

const STATIC_FILES: &[(&str, &str, &str)] = &[
    ("/admin", HTML, INDEX_HTML),
    ("/admin/", HTML, INDEX_HTML),
    ("/admin/index.html", HTML, INDEX_HTML),
    ("/admin/admin.css", CSS, ADMIN_CSS),
    ("/admin/admin.js", JS, ADMIN_JS),
    ("/admin/admin-views.css", CSS, ADMIN_VIEWS_CSS),
    ("/admin/admin-users.js", JS, ADMIN_USERS_JS),
    ("/admin/admin-panels.js", JS, ADMIN_PANELS_JS),
];

const STATIC_HEADERS: &[(&str, &str)] = &[
    (
        "content-security-policy",
        "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
         img-src 'self' data: blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
    ),
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "no-referrer"),
    ("x-frame-options", "DENY"),
    ("cache-control", "no-cache"),
    HSTS,
];

pub(crate) fn static_file(request: &Request) -> Response {
    if request.method != Method::GET && request.method != Method::HEAD {
        return Response::not_found();
    }
    let Some(&(_, content_type, body)) = STATIC_FILES
        .iter()
        .find(|(path, _, _)| *path == request.path)
    else {
        return Response::not_found();
    };
    Response {
        status: StatusCode::OK,
        content_type,
        headers: STATIC_HEADERS.to_vec(),
        etag: None,
        body: body.as_bytes().to_vec(),
    }
}

async fn require_admin(state: &ServerState, request: &Request) -> Result<SessionRow, Response> {
    let session = session(state, request).await?;
    if !session.user.is_admin {
        return Err(fail(
            StatusCode::FORBIDDEN,
            "admin_required",
            "only an administrator can do this",
        ));
    }
    Ok(session)
}

pub(crate) async fn handle(state: &ServerState, request: &Request, segments: &[&str]) -> Handled {
    let admin = require_admin(state, request).await?;
    match (&request.method, segments) {
        (&Method::GET, ["users"]) => users::users(state).await,
        (&Method::POST, ["users"]) => users::create_user(state, request).await,
        (&Method::PATCH, ["users", user]) => users::update_user(state, request, &admin, user).await,
        (&Method::DELETE, ["users", user]) => users::delete_user(state, &admin, user).await,
        (&Method::POST, ["users", user, "password"]) => {
            users::set_password(state, request, user).await
        }
        (&Method::DELETE, ["users", user, "avatar"]) => users::delete_avatar(state, user).await,
        (&Method::GET, ["invitations"]) => invitations::invitations(state).await,
        (&Method::POST, ["invitations"]) => invitations::create(state, request, &admin).await,
        (&Method::DELETE, ["invitations", invitation]) => {
            invitations::revoke(state, invitation).await
        }
        (&Method::GET, ["usage"]) => status::usage(state, request).await,
        (&Method::GET, ["rooms"]) => status::rooms(state),
        (&Method::GET, ["settings"]) => status::settings(state),
        _ => Err(Response::not_found()),
    }
}
