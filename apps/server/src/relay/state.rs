use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use tracing::debug;

use coroom_transport::proto::relay::TOKEN_ID_LEN;
use coroom_transport::proto::signal::PeerId;
use coroom_transport::relay::BINDING_LIFETIME;

use super::bucket::Bucket;
use super::{Grant, RoomCounters, SWEEP_INTERVAL, Token};

#[derive(Debug)]
pub(super) struct Binding {
    pub(super) grant: Grant,
    pub(super) local: Option<IpAddr>,
    pub(super) last: Instant,
    pub(super) downlink: Option<Bucket>,
    pub(super) uplink: Option<Bucket>,
}

#[derive(Debug, Default)]
pub(super) struct Batch {
    pub(super) to: Option<(SocketAddr, Option<IpAddr>)>,
    pub(super) segment: usize,
    pub(super) count: usize,
    pub(super) closed: bool,
    pub(super) buf: Vec<u8>,
}

#[derive(Debug)]
pub(super) struct RelayInner {
    pub(super) grants: HashMap<[u8; TOKEN_ID_LEN], (Token, Grant)>,
    pub(super) bindings: HashMap<SocketAddr, Binding>,
    pub(super) peers: HashMap<(u64, PeerId), SocketAddr>,
    pub(super) rooms: HashMap<u64, RoomCounters>,
    pub(super) uncharged: HashMap<u64, (Option<i64>, u64)>,
    pub(super) batch: Batch,
    pub(super) last_sweep: Instant,
}

impl Default for RelayInner {
    fn default() -> Self {
        Self {
            grants: HashMap::new(),
            bindings: HashMap::new(),
            peers: HashMap::new(),
            rooms: HashMap::new(),
            uncharged: HashMap::new(),
            batch: Batch::default(),
            last_sweep: Instant::now(),
        }
    }
}

impl RelayInner {
    pub(super) fn unbind(&mut self, addr: &SocketAddr) {
        if let Some(binding) = self.bindings.remove(addr) {
            let key = (binding.grant.room, binding.grant.peer);
            if self.peers.get(&key) == Some(addr) {
                self.peers.remove(&key);
            }
        }
    }

    pub(super) fn sweep(&mut self, now: Instant) {
        if now.saturating_duration_since(self.last_sweep) < SWEEP_INTERVAL {
            return;
        }
        self.last_sweep = now;
        let expired: Vec<SocketAddr> = self
            .bindings
            .iter()
            .filter(|(_, binding)| now.saturating_duration_since(binding.last) > BINDING_LIFETIME)
            .map(|(addr, _)| *addr)
            .collect();
        for addr in expired {
            debug!(%addr, "relay: binding expired");
            self.unbind(&addr);
        }
        let live: HashSet<u64> = self.grants.values().map(|(_, grant)| grant.room).collect();
        self.rooms.retain(|room, _| live.contains(room));
    }

    pub(super) fn close_room(&mut self, room: u64) {
        self.grants.retain(|_, (_, grant)| grant.room != room);
        let addrs: Vec<SocketAddr> = self
            .bindings
            .iter()
            .filter(|(_, binding)| binding.grant.room == room)
            .map(|(addr, _)| *addr)
            .collect();
        for addr in addrs {
            self.unbind(&addr);
        }
        self.rooms.remove(&room);
        self.uncharged.remove(&room);
    }
}
