use std::collections::BTreeSet;

use tracing::{debug, warn};

use coroom_transport::proto::signal::SignalMessage;

use super::Hub;
use super::state::SessionId;

impl Hub {
    pub(super) async fn announce_activity(&self, user: i64) {
        let friends = self.friend_ids(Some(user)).await;
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if !inner.is_online(user) {
            return;
        }
        let message = SignalMessage::Activity {
            user: u64::try_from(user).unwrap_or(0),
            activity: inner.activity_of(user),
        };
        for friend in &friends {
            inner.deliver_user(*friend, &message);
        }
    }

    pub(super) async fn announce_session_activity(&self, session: SessionId) {
        let user = self.inner.lock().ok().and_then(|inner| {
            inner
                .sessions
                .get(&session)
                .and_then(|entry| entry.account.user)
        });
        if let Some(user) = user {
            self.announce_activity(user).await;
        }
    }

    pub(super) fn announce(&self, user: i64, friends: &[i64], online: bool) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if inner.is_online(user) != online {
            debug!(user, online, "stale presence announcement; dropped");
            return;
        }
        let message = SignalMessage::Presence {
            user: u64::try_from(user).unwrap_or(0),
            online,
        };
        for friend in friends {
            inner.deliver_user(*friend, &message);
        }
    }

    pub async fn avatar_changed(&self, user: i64) {
        let Some(db) = &self.db else {
            return;
        };
        let _order = self.avatar_order.lock().await;
        let avatar = match db.user_by_id(user).await {
            Ok(Some(row)) => row.avatar,
            Ok(None) => return,
            Err(err) => {
                warn!(user, %err, "could not read the avatar to announce it");
                return;
            }
        };
        let friends = self.friend_ids(Some(user)).await;
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        for session in inner.sessions.values_mut() {
            if session.account.user == Some(user) {
                session.account.avatar = avatar;
            }
        }
        let mut targets: BTreeSet<i64> = friends.into_iter().collect();
        targets.insert(user);
        for room in inner.rooms.values_mut() {
            let mut inside = false;
            for member in std::iter::once(&mut room.host).chain(room.guests.values_mut()) {
                if member.account.user == Some(user) {
                    member.account.avatar = avatar;
                    inside = true;
                }
            }
            if inside {
                targets.extend(room.members().filter_map(|member| member.account.user));
            }
        }
        let message = SignalMessage::Avatar {
            user: u64::try_from(user).unwrap_or(0),
            avatar,
        };
        for target in targets {
            inner.deliver_user(target, &message);
        }
    }
}
