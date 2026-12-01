use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use tracing::{debug, info};

use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::control::Role;
use coroom_transport::proto::relay::{COOKIE_LEN, ErrorCode, Frame, TOKEN_ID_LEN};
#[cfg(feature = "fuzzing")]
use coroom_transport::quic::canonical;
use coroom_transport::relay::{BINDING_LIFETIME, bind_mac, bound_mac, mac, mac_eq};
use coroom_transport::socket::UdpIo;

use super::bucket::Bucket;
use super::state::Binding;
use super::{COOKIE_EPOCH, Relay};

impl Relay {
    #[cfg(feature = "fuzzing")]
    pub(crate) fn current_cookie(
        &self,
        from: SocketAddr,
        token_id: &[u8; TOKEN_ID_LEN],
    ) -> [u8; COOKIE_LEN] {
        self.cookie(canonical(from), token_id, self.epoch(Instant::now()))
    }

    pub(super) fn cookie(
        &self,
        from: SocketAddr,
        token_id: &[u8; TOKEN_ID_LEN],
        epoch: u64,
    ) -> [u8; COOKIE_LEN] {
        let mut message = format!("{from}").into_bytes();
        message.extend_from_slice(token_id);
        message.extend_from_slice(&epoch.to_be_bytes());
        mac(&self.secret, &message)
    }

    fn epoch(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.started).as_secs() / COOKIE_EPOCH.as_secs()
    }

    pub(super) fn reply(io: &UdpIo, to: SocketAddr, local: Option<IpAddr>, frame: Frame<'_>) {
        if let Err(err) = io.send(to, local, &frame.encode(), None) {
            debug!(%to, error = %err, "relay: reply not sent");
        }
    }

    pub(super) fn allocate(
        &self,
        io: &UdpIo,
        from: SocketAddr,
        local: Option<IpAddr>,
        version: u16,
        token_id: [u8; TOKEN_ID_LEN],
    ) {
        if version != PROTOCOL_VERSION {
            return Self::reply(io, from, local, Frame::Error(ErrorCode::Version));
        }
        let known = self
            .inner
            .lock()
            .is_ok_and(|inner| inner.grants.contains_key(&token_id));
        if !known {
            return Self::reply(io, from, local, Frame::Error(ErrorCode::UnknownToken));
        }
        let cookie = self.cookie(from, &token_id, self.epoch(Instant::now()));
        Self::reply(io, from, local, Frame::Challenge { token_id, cookie });
    }

    pub(super) fn bind(
        &self,
        io: &UdpIo,
        from: SocketAddr,
        local: Option<IpAddr>,
        token_id: [u8; TOKEN_ID_LEN],
        cookie: [u8; COOKIE_LEN],
        signature: [u8; COOKIE_LEN],
    ) {
        let now = Instant::now();
        let epoch = self.epoch(now);
        let fresh = [epoch, epoch.saturating_sub(1)]
            .iter()
            .any(|epoch| mac_eq(&cookie, &self.cookie(from, &token_id, *epoch)));
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let Some((token, grant)) = inner.grants.get(&token_id).copied() else {
            drop(inner);
            return Self::reply(io, from, local, Frame::Error(ErrorCode::UnknownToken));
        };
        if !fresh || !mac_eq(&signature, &bind_mac(&token, &token_id, &cookie)) {
            drop(inner);
            return Self::reply(io, from, local, Frame::Error(ErrorCode::BadSignature));
        }
        if let Some(previous) = inner.peers.get(&(grant.room, grant.peer)).copied()
            && previous != from
        {
            inner.unbind(&previous);
        }
        inner.unbind(&from);
        let limited = (self.max_kbps > 0 && grant.role == Role::Guest).then_some(self.max_kbps);
        inner.bindings.insert(
            from,
            Binding {
                grant,
                local,
                last: now,
                downlink: limited.map(Bucket::new),
                uplink: limited.map(Bucket::new),
            },
        );
        inner.peers.insert((grant.room, grant.peer), from);
        drop(inner);
        info!(room = grant.room, peer = grant.peer, role = ?grant.role, "relay: peer bound");
        let lifetime_s = BINDING_LIFETIME.as_secs() as u16;
        Self::reply(
            io,
            from,
            local,
            Frame::Bound {
                cookie,
                peer: grant.peer,
                lifetime_s,
                mac: bound_mac(&token, &cookie, grant.peer, lifetime_s),
            },
        );
    }

    pub(super) fn refresh(&self, io: &UdpIo, from: SocketAddr, local: Option<IpAddr>) {
        let bound = self.inner.lock().is_ok_and(|mut inner| {
            let now = Instant::now();
            inner.sweep(now);
            inner
                .bindings
                .get_mut(&from)
                .map(|binding| binding.last = now)
                .is_some()
        });
        let frame = if bound {
            Frame::Refreshed
        } else {
            Frame::Error(ErrorCode::NotBound)
        };
        Self::reply(io, from, local, frame);
    }
}
