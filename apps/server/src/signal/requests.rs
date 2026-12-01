use std::time::Instant;

use tracing::warn;

use coroom_transport::proto::signal::{ErrorCode, SignalMessage, UserId};

use super::state::SessionId;
use super::{
    Hub, JOIN_REQUEST_EVERY, JOIN_REQUEST_TTL, Rejection, Reply, no_room, poisoned, rejected,
};
use crate::db::Db;

const JOIN_NEEDS_ACCOUNT: &str = "asking to join needs an account (it does not work in development \
                                  mode)";

fn user(to_user: UserId) -> Result<i64, Rejection> {
    i64::try_from(to_user).map_err(|_| rejected(ErrorCode::BadRequest, "invalid user"))
}

async fn friends(db: &Db, from: i64, to: i64, refusal: &str) -> Result<(), Rejection> {
    let friends = db.are_friends(from, to).await.map_err(|err| {
        warn!(error = %err, "could not check the friendship");
        rejected(ErrorCode::Internal, "database error")
    })?;
    friends
        .then_some(())
        .ok_or_else(|| rejected(ErrorCode::NotFriend, refusal))
}

impl Hub {
    pub(super) async fn join_request(&self, session: SessionId, to_user: UserId) -> Reply {
        let account = self.session_account(session)?;
        let (Some(db), Some(from)) = (&self.db, account.user) else {
            return Err(rejected(ErrorCode::BadRequest, JOIN_NEEDS_ACCOUNT));
        };
        let to = user(to_user)?;
        if to == from {
            return Err(rejected(
                ErrorCode::BadRequest,
                "you cannot ask to join your own room",
            ));
        }
        friends(db, from, to, "you can only ask to join a friend's room").await?;
        let mut inner = self.inner.lock().map_err(|_| poisoned())?;
        let now = Instant::now();
        if inner
            .join_requests
            .get(&(from, to))
            .is_some_and(|last| now.duration_since(*last) < JOIN_REQUEST_EVERY)
        {
            return Err(rejected(
                ErrorCode::BadRequest,
                "you already asked: wait for an answer",
            ));
        }
        let host_session = inner
            .hosted_room(to)
            .map(|room| room.host.session)
            .ok_or_else(|| rejected(ErrorCode::RoomNotFound, "your friend has no open room"))?;
        inner.join_requests.insert((from, to), now);
        inner
            .join_requests
            .retain(|_, last| now.duration_since(*last) < JOIN_REQUEST_TTL);
        let message = SignalMessage::JoinRequested {
            from_user: account.user_id(),
            from_name: account.name,
        };
        inner.deliver(host_session, message);
        Ok(Vec::new())
    }

    pub(super) fn join_decline(&self, session: SessionId, to_user: UserId) -> Reply {
        let account = self.session_account(session)?;
        let Some(from) = account.user else {
            return Err(rejected(ErrorCode::BadRequest, JOIN_NEEDS_ACCOUNT));
        };
        let to = user(to_user)?;
        let mut inner = self.inner.lock().map_err(|_| poisoned())?;
        if inner.hosted_room(from).is_none() {
            return Err(rejected(
                ErrorCode::BadRequest,
                "only the host of a room can answer",
            ));
        }
        let asked = inner.join_requests.remove(&(to, from));
        if asked.is_none_or(|at| at.elapsed() >= JOIN_REQUEST_TTL) {
            return Err(rejected(
                ErrorCode::BadRequest,
                "that user has not asked to join",
            ));
        }
        let message = SignalMessage::JoinDeclined {
            from_user: account.user_id(),
            from_name: account.name,
        };
        inner.deliver_user(to, &message);
        Ok(Vec::new())
    }

    pub(super) async fn invite(&self, session: SessionId, to_user: UserId, code: &str) -> Reply {
        let account = self.session_account(session)?;
        let (Some(db), Some(from)) = (&self.db, account.user) else {
            return Err(rejected(
                ErrorCode::BadRequest,
                "invitations need an account (they do not work in development mode)",
            ));
        };
        let to = user(to_user)?;
        if to == from {
            return Err(rejected(
                ErrorCode::BadRequest,
                "you cannot invite yourself",
            ));
        }
        let code = code.trim().to_ascii_uppercase();
        {
            let inner = self.inner.lock().map_err(|_| poisoned())?;
            let room = inner
                .codes
                .get(&code)
                .and_then(|id| inner.rooms.get(id))
                .ok_or_else(|| no_room(&code))?;
            if room.host.account.user != Some(from) {
                return Err(rejected(
                    ErrorCode::BadRequest,
                    "only the host can invite to their room",
                ));
            }
        }
        let refusal = "you can only invite your friends (or give them the room code)";
        friends(db, from, to, refusal).await?;
        let mut inner = self.inner.lock().map_err(|_| poisoned())?;
        let message = SignalMessage::Invited {
            from_user: account.user_id(),
            from_name: account.name,
            code,
        };
        if inner.deliver_user(to, &message) == 0 {
            return Err(rejected(
                ErrorCode::UserOffline,
                "your friend is not connected: give them the room code",
            ));
        }
        Ok(Vec::new())
    }
}
