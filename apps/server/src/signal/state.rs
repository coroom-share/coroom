use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::Instant;

use tokio::sync::{mpsc, oneshot};

use coroom_transport::proto::signal::{PeerId, SignalMessage, UserId};

pub(super) type SessionId = u64;

#[derive(Debug, Clone)]
pub(super) struct Account {
    pub(super) user: Option<i64>,
    pub(super) name: String,
    pub(super) avatar: Option<u64>,
    pub(super) device_pk: Option<[u8; 32]>,
    pub(super) device: String,
}

impl Account {
    pub(super) fn user_id(&self) -> UserId {
        self.user.and_then(|id| u64::try_from(id).ok()).unwrap_or(0)
    }
}

#[derive(Debug)]
pub(super) struct Member {
    pub(super) session: SessionId,
    pub(super) identity_pk: [u8; 32],
    pub(super) account: Account,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RelayState {
    Available,
    Disabled,
    Quota,
}

#[derive(Debug)]
pub(super) struct Room {
    pub(super) code: String,
    pub(super) host: Member,
    pub(super) guests: BTreeMap<PeerId, Member>,
    pub(super) next_peer: PeerId,
    pub(super) relay: RelayState,
}

impl Room {
    pub(super) fn members(&self) -> impl Iterator<Item = &Member> {
        std::iter::once(&self.host).chain(self.guests.values())
    }
}

#[derive(Debug, Default)]
pub(super) struct Left {
    pub(super) last: Option<i64>,
    pub(super) changed: Vec<i64>,
}

#[derive(Debug)]
pub(super) struct Session {
    pub(super) tx: mpsc::Sender<SignalMessage>,
    pub(super) close: Option<oneshot::Sender<()>>,
    pub(super) member: Option<(u64, PeerId)>,
    pub(super) account: Account,
}

impl Session {
    pub(super) fn close(&mut self) {
        if let Some(close) = self.close.take() {
            let _ = close.send(());
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum FailureKey {
    User(i64),
    Session(SessionId),
}

#[derive(Debug, Default)]
pub(super) struct HubInner {
    pub(super) sessions: HashMap<SessionId, Session>,
    pub(super) rooms: HashMap<u64, Room>,
    pub(super) codes: HashMap<String, u64>,
    pub(super) online: HashMap<i64, HashSet<SessionId>>,
    pub(super) join_failures: HashMap<FailureKey, VecDeque<Instant>>,
    pub(super) join_requests: HashMap<(i64, i64), Instant>,
    pub(super) next_session: SessionId,
    pub(super) next_room: u64,
}
