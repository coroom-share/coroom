use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio::sync::mpsc;

use coroom_transport::proto::signal::PeerId;
use coroom_transport::relay::token_id;

use super::state::RelayInner;
use super::{Grant, RoomCounters, Token};
use crate::quota::Quota;

#[derive(Debug)]
pub struct Relay {
    pub(super) inner: Mutex<RelayInner>,
    pub(super) secret: [u8; 32],
    pub(super) started: Instant,
    pub(super) enabled: bool,
    pub(super) total_bytes: AtomicU64,
    pub(super) quota: Option<Arc<Quota>>,
    pub(super) max_kbps: u32,
    pub(super) exceeded: Mutex<Option<mpsc::UnboundedSender<u64>>>,
}

fn random_bytes<const N: usize>() -> Option<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes)
}

impl Relay {
    pub fn new() -> Arc<Self> {
        Self::with_limits(None, 0)
    }

    pub fn with_limits(quota: Option<Arc<Quota>>, max_kbps: u32) -> Arc<Self> {
        Self::build(quota, max_kbps, true)
    }

    pub fn disabled(quota: Option<Arc<Quota>>) -> Arc<Self> {
        Self::build(quota, 0, false)
    }

    fn build(quota: Option<Arc<Quota>>, max_kbps: u32, enabled: bool) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(RelayInner::default()),
            secret: random_bytes().unwrap_or([0; 32]),
            started: Instant::now(),
            enabled,
            total_bytes: AtomicU64::new(0),
            quota,
            max_kbps,
            exceeded: Mutex::new(None),
        })
    }

    pub fn max_kbps(&self) -> u32 {
        self.max_kbps
    }

    pub fn set_exceeded_sender(&self, sender: mpsc::UnboundedSender<u64>) {
        if let Ok(mut exceeded) = self.exceeded.lock() {
            *exceeded = Some(sender);
        }
    }

    pub fn counters(&self) -> HashMap<u64, RoomCounters> {
        self.inner
            .lock()
            .map(|inner| inner.rooms.clone())
            .unwrap_or_default()
    }

    pub fn grant(&self, grant: Grant) -> Option<Token> {
        let token: Token = random_bytes()?;
        if let Ok(mut inner) = self.inner.lock() {
            inner.grants.insert(token_id(&token), (token, grant));
            inner.rooms.entry(grant.room).or_default();
        }
        Some(token)
    }

    pub fn revoke_peer(&self, room: u64, peer: PeerId) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        inner
            .grants
            .retain(|_, (_, grant)| !(grant.room == room && grant.peer == peer));
        if let Some(addr) = inner.peers.get(&(room, peer)).copied() {
            inner.unbind(&addr);
        }
    }

    pub fn close_room(&self, room: u64) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.close_room(room);
        }
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes.load(Ordering::Relaxed)
    }

    pub fn room_bytes(&self) -> Vec<u64> {
        let mut bytes: Vec<u64> = self
            .inner
            .lock()
            .map(|inner| inner.rooms.values().map(|room| room.bytes).collect())
            .unwrap_or_default();
        bytes.sort_unstable_by(|a, b| b.cmp(a));
        bytes
    }

    pub fn bound_peers(&self) -> usize {
        self.inner
            .lock()
            .map(|inner| inner.bindings.len())
            .unwrap_or(0)
    }
}
