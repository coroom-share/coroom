use coroom_transport::proto::api::{AddFriend, AddFriendResult, FriendRequest, Friends};

use super::reply::{
    Handled, as_u64, bad_request, body, created, db_error, empty, id, not_found, ok, slow_down,
};
use super::session::{friend_dto, session};
use crate::ServerState;
use crate::auth::Action;
use crate::db::{FriendOutcome, FriendRequestRow};
use crate::routes::{Request, Response};

pub(super) async fn friends(state: &ServerState, request: &Request) -> Handled {
    let session = session(state, request).await?;
    let user = session.user.id;
    let friends = state.db.friends(user).await.map_err(db_error)?;
    let request_dto = |row: &FriendRequestRow| FriendRequest {
        id: as_u64(row.id),
        user: friend_dto(state, &row.other, false),
        created_at: row.created_at,
    };
    let incoming = state
        .db
        .friend_requests(user, true)
        .await
        .map_err(db_error)?;
    let outgoing = state
        .db
        .friend_requests(user, false)
        .await
        .map_err(db_error)?;
    ok(&Friends {
        friends: friends
            .iter()
            .map(|friend| friend_dto(state, friend, true))
            .collect(),
        incoming: incoming.iter().map(request_dto).collect(),
        outgoing: outgoing.iter().map(request_dto).collect(),
    })
}

pub(super) async fn add_friend(state: &ServerState, request: &Request) -> Handled {
    let session = session(state, request).await?;
    if !state.auth.allow(Action::FriendRequest, session.user.id) {
        return Err(slow_down());
    }
    let add: AddFriend = body(request)?;
    let username = add.username.trim();
    let other = state
        .db
        .user_by_name(username)
        .await
        .map_err(db_error)?
        .ok_or_else(|| {
            not_found(
                "user_not_found",
                &format!("user \"{username}\" does not exist"),
            )
        })?;
    if other.id == session.user.id {
        return Err(bad_request("you cannot be your own friend"));
    }
    let outcome = state
        .db
        .request_friend(session.user.id, other.id)
        .await
        .map_err(db_error)?;
    let accepted = matches!(
        outcome,
        FriendOutcome::Accepted | FriendOutcome::AlreadyFriends
    );
    if outcome == FriendOutcome::Requested {
        state
            .hub
            .friend_requested(other.id, session.user.id, &session.user.display_name);
    }
    created(&AddFriendResult {
        accepted,
        user: friend_dto(state, &other, accepted),
    })
}

pub(super) async fn accept_friend(
    state: &ServerState,
    request: &Request,
    segment: &str,
) -> Handled {
    let session = session(state, request).await?;
    let request_id = id(segment)?;
    let from = state
        .db
        .accept_friend(request_id, session.user.id)
        .await
        .map_err(db_error)?;
    let other = state
        .db
        .user_by_id(from)
        .await
        .map_err(db_error)?
        .ok_or_else(Response::not_found)?;
    ok(&AddFriendResult {
        accepted: true,
        user: friend_dto(state, &other, true),
    })
}

pub(super) async fn decline_friend(
    state: &ServerState,
    request: &Request,
    segment: &str,
) -> Handled {
    let session = session(state, request).await?;
    let request_id = id(segment)?;
    let deleted = state
        .db
        .delete_friend_request(request_id, session.user.id)
        .await
        .map_err(db_error)?;
    if !deleted {
        return Err(not_found("not_found", "that friend request does not exist"));
    }
    empty()
}

pub(super) async fn remove_friend(
    state: &ServerState,
    request: &Request,
    segment: &str,
) -> Handled {
    let session = session(state, request).await?;
    let other = id(segment)?;
    let removed = state
        .db
        .remove_friend(session.user.id, other)
        .await
        .map_err(db_error)?;
    if !removed {
        return Err(not_found(
            "not_friends",
            "that user is not on your friends list",
        ));
    }
    empty()
}
