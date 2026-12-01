use std::sync::{Arc, Mutex};

use tokio::sync::{mpsc, oneshot};

use coroom_transport::proto::signal::{Activity, ErrorCode, SignalMessage};

use super::state::{Account, HubInner, RelayState, Session, SessionId};
use super::{HubConfig, QUOTA_MESSAGE, Rejection, RoomSummary, error, poisoned, rejected};
use crate::db::Db;
use crate::quota::Quota;
use crate::relay::Relay;

#[derive(Debug)]
pub struct Hub {
    pub(super) config: HubConfig,
    pub(super) relay: Arc<Relay>,
    pub(super) db: Option<Db>,
    pub(super) quota: Option<Arc<Quota>>,
    pub(super) inner: Mutex<HubInner>,
    pub(super) avatar_order: tokio::sync::Mutex<()>,
}

impl Hub {
    pub fn new(config: HubConfig, relay: Arc<Relay>) -> Arc<Self> {
        Self::build(config, relay, None, None)
    }

    pub fn with_accounts(
        config: HubConfig,
        relay: Arc<Relay>,
        db: Db,
        quota: Arc<Quota>,
    ) -> Arc<Self> {
        Self::build(config, relay, Some(db), Some(quota))
    }

    fn build(
        config: HubConfig,
        relay: Arc<Relay>,
        db: Option<Db>,
        quota: Option<Arc<Quota>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            config,
            relay,
            db,
            quota,
            inner: Mutex::new(HubInner::default()),
            avatar_order: tokio::sync::Mutex::new(()),
        })
    }

    pub fn rooms(&self) -> usize {
        self.inner
            .lock()
            .map(|inner| inner.rooms.len())
            .unwrap_or(0)
    }

    pub fn room_summaries(&self) -> Vec<RoomSummary> {
        self.inner
            .lock()
            .map(|inner| {
                inner
                    .rooms
                    .iter()
                    .map(|(id, room)| RoomSummary {
                        id: *id,
                        guests: room.guests.len(),
                        relay: room.relay == RelayState::Available,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn friend_requested(&self, to: i64, from: i64, from_name: &str) {
        if let Ok(mut inner) = self.inner.lock() {
            let message = SignalMessage::FriendRequested {
                from_user: u64::try_from(from).unwrap_or(0),
                from_name: from_name.to_owned(),
            };
            inner.deliver_user(to, &message);
        }
    }

    pub fn is_online(&self, user: i64) -> bool {
        self.inner
            .lock()
            .map(|inner| inner.is_online(user))
            .unwrap_or(false)
    }

    pub fn activity(&self, user: i64) -> Activity {
        self.inner
            .lock()
            .map(|inner| inner.activity_of(user))
            .unwrap_or_default()
    }

    pub fn disconnect_user(&self, user: i64) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        for session in inner.sessions_of(user) {
            let message = error(
                ErrorCode::Unauthorized,
                "the administrator has closed your session",
            );
            inner.deliver(session, message);
            if let Some(entry) = inner.sessions.get_mut(&session) {
                entry.close();
            }
        }
    }

    pub fn quota_cut(&self, room: u64) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let Some(entry) = inner.rooms.get_mut(&room) else {
            return;
        };
        entry.relay = RelayState::Quota;
        let sessions: Vec<SessionId> = entry.members().map(|member| member.session).collect();
        for session in sessions {
            let message = SignalMessage::QuotaExceeded {
                message: QUOTA_MESSAGE.to_owned(),
            };
            inner.deliver(session, message);
        }
    }

    pub async fn watch_quota(self: Arc<Self>, mut cuts: mpsc::UnboundedReceiver<u64>) {
        while let Some(room) = cuts.recv().await {
            self.quota_cut(room);
        }
    }

    pub(super) fn register(
        &self,
        tx: mpsc::Sender<SignalMessage>,
        close: oneshot::Sender<()>,
        account: Account,
    ) -> Option<(SessionId, bool)> {
        let mut inner = self.inner.lock().ok()?;
        let id = inner.next_session;
        inner.next_session += 1;
        let mut first = false;
        if let Some(user) = account.user {
            let set = inner.online.entry(user).or_default();
            first = set.is_empty();
            set.insert(id);
        }
        let session = Session {
            tx,
            close: Some(close),
            member: None,
            account,
        };
        inner.sessions.insert(id, session);
        Some((id, first))
    }

    pub(super) fn session_account(&self, session: SessionId) -> Result<Account, Rejection> {
        let inner = self.inner.lock().map_err(|_| poisoned())?;
        inner
            .sessions
            .get(&session)
            .map(|entry| entry.account.clone())
            .ok_or_else(|| rejected(ErrorCode::Internal, "unknown session"))
    }

    pub(super) async fn friend_ids(&self, user: Option<i64>) -> Vec<i64> {
        match (&self.db, user) {
            (Some(db), Some(user)) => db.friend_ids(user).await.unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}
