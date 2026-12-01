use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::time::Instant;

use tracing::{debug, warn};

use coroom_transport::proto::control::Role;
use coroom_transport::proto::relay::{data_peer, set_data_peer};
use coroom_transport::proto::signal::HOST_PEER_ID;
use coroom_transport::socket::UdpIo;

use super::state::{Batch, RelayInner};
use super::{MAX_BATCH_BYTES, Relay};

impl Relay {
    pub(super) fn forward(&self, io: &UdpIo, from: SocketAddr, frame: &mut [u8]) -> bool {
        let Some(dest) = data_peer(frame) else {
            return true;
        };
        let now = Instant::now();
        let Ok(mut inner) = self.inner.lock() else {
            return true;
        };
        inner.sweep(now);
        let Some(source) = inner.bindings.get(&from) else {
            return false;
        };
        let grant = source.grant;
        let allowed = match grant.role {
            Role::Host => dest != HOST_PEER_ID,
            Role::Guest => dest == HOST_PEER_ID,
        };
        let target = allowed
            .then(|| inner.peers.get(&(grant.room, dest)).copied())
            .flatten();
        let Some(target) = target else {
            return true;
        };
        let len = frame.len();
        let admitted = {
            let RelayInner { bindings, .. } = &mut *inner;
            let mut pass = true;
            if let Some(binding) = bindings.get_mut(&from) {
                binding.last = now;
                if let Some(bucket) = binding.uplink.as_mut() {
                    pass &= bucket.allow(len, now);
                }
            }
            let local = match bindings.get_mut(&target) {
                Some(binding) => {
                    if pass && let Some(bucket) = binding.downlink.as_mut() {
                        pass &= bucket.allow(len, now);
                    }
                    binding.local
                }
                None => None,
            };
            pass.then_some(local)
        };
        let counters = inner.rooms.entry(grant.room).or_default();
        let Some(local) = admitted else {
            counters.dropped += 1;
            if counters.dropped.is_power_of_two() {
                warn!(
                    room = grant.room,
                    dropped = counters.dropped,
                    max_kbps = self.max_kbps,
                    "relay dropped datagrams over the per-guest rate limit"
                );
            }
            return true;
        };
        counters.bytes += len as u64;
        let entry = inner
            .uncharged
            .entry(grant.room)
            .or_insert((grant.host_user, 0));
        entry.1 += len as u64;
        set_data_peer(frame, grant.peer);
        let batch = &mut inner.batch;
        let fits = batch.to == Some((target, local))
            && !batch.closed
            && len <= batch.segment
            && batch.count < io.max_gso_segments()
            && batch.buf.len() + len <= MAX_BATCH_BYTES;
        if !fits {
            Self::send_batch(io, batch);
            batch.to = Some((target, local));
            batch.segment = len;
        }
        batch.buf.extend_from_slice(frame);
        batch.count += 1;
        batch.closed = len < batch.segment;
        self.total_bytes.fetch_add(len as u64, Ordering::Relaxed);
        true
    }

    pub(super) fn send_batch(io: &UdpIo, batch: &mut Batch) {
        if let Some((to, local)) = batch.to.take()
            && !batch.buf.is_empty()
            && let Err(err) = io.send(to, local, &batch.buf, Some(batch.segment))
        {
            debug!(%to, error = %err, "relay: packets not forwarded");
        }
        batch.buf.clear();
        batch.count = 0;
        batch.closed = false;
    }

    pub(super) fn charge_pending(&self) {
        let pending: Vec<(u64, Option<i64>, u64)> = match self.inner.lock() {
            Ok(mut inner) => inner
                .uncharged
                .drain()
                .map(|(room, (user, bytes))| (room, user, bytes))
                .collect(),
            Err(_) => return,
        };
        let Some(quota) = &self.quota else {
            return;
        };
        for (room, user, bytes) in pending {
            let Some(user) = user else {
                continue;
            };
            if quota.charge(user, bytes) {
                continue;
            }
            warn!(room, "relay: monthly quota exhausted; cutting the room");
            self.close_room(room);
            if let Ok(exceeded) = self.exceeded.lock()
                && let Some(sender) = exceeded.as_ref()
            {
                let _ = sender.send(room);
            }
        }
    }
}
