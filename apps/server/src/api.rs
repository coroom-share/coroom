mod avatar;
mod friends;
mod login;
mod me;
mod reply;
mod session;

use http::Method;

use crate::ServerState;
use crate::routes::{Request, Response};

pub(crate) use reply::{
    Handled, as_u64, bad_request, body, created, db_error, empty, fail, id, internal, not_found, ok,
};
pub(crate) use session::{hash, session, user_dto, validate_new_user};

pub(crate) async fn handle(state: &ServerState, request: &Request, rest: &str) -> Response {
    let segments: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    let result = match (&request.method, segments.as_slice()) {
        (&Method::GET, ["setup"]) => login::setup_status(state).await,
        (&Method::POST, ["setup"]) => login::setup(state, request).await,
        (&Method::POST, ["auth", "login"]) => login::login(state, request).await,
        (&Method::POST, ["auth", "login", "complete"]) => {
            login::login_complete(state, request).await
        }
        (&Method::POST, ["auth", "logout"]) => login::logout(state, request).await,
        (&Method::GET, ["me"]) => me::me(state, request).await,
        (&Method::GET, ["me", "devices"]) => me::devices(state, request).await,
        (&Method::DELETE, ["me", "devices", id]) => me::delete_device(state, request, id).await,
        (&Method::PUT, ["me", "avatar"]) => avatar::set_avatar(state, request).await,
        (&Method::DELETE, ["me", "avatar"]) => avatar::delete_avatar(state, request).await,
        (&Method::GET, ["users", id, "avatar"]) => avatar::avatar(state, request, id).await,
        (&Method::POST, ["invitations", "redeem"]) => me::redeem(state, request).await,
        (&Method::GET, ["friends"]) => friends::friends(state, request).await,
        (&Method::POST, ["friends"] | ["friends", "requests"]) => {
            friends::add_friend(state, request).await
        }
        (&Method::POST, ["friends", "requests", id, "accept"]) => {
            friends::accept_friend(state, request, id).await
        }
        (&Method::DELETE, ["friends", "requests", id]) => {
            friends::decline_friend(state, request, id).await
        }
        (&Method::DELETE, ["friends", id]) => friends::remove_friend(state, request, id).await,
        (&Method::GET, ["usage"]) => me::usage(state, request).await,
        (_, ["admin", ..]) => crate::admin::handle(state, request, &segments[1..]).await,
        _ => Err(Response::not_found()),
    };
    result.unwrap_or_else(|response| response)
}
