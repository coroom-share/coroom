use std::net::{Ipv4Addr, SocketAddr};

use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::control::Role;
use coroom_transport::proto::relay::Frame;
use coroom_transport::proto::signal::{HOST_PEER_ID, PeerId};
use coroom_transport::relay::{bind_mac, token_id};
use coroom_transport::socket::{Segment, SegmentHook};

use crate::ServerError;
use crate::relay::{Grant, Relay, Token};

use super::Harness;

const RELAY_ROOM: u64 = 1;

const RELAY_GUEST: PeerId = 1;

pub fn relay_source(index: u8) -> SocketAddr {
    (Ipv4Addr::new(127, 0, 0, 2 + index % 4), 9).into()
}

pub(super) fn grant_tokens(relay: &Relay) -> Result<[Token; 2], ServerError> {
    let grant = |peer, role| Grant {
        room: RELAY_ROOM,
        peer,
        role,
        identity_pk: [0; 32],
        host_user: None,
    };
    match (
        relay.grant(grant(HOST_PEER_ID, Role::Host)),
        relay.grant(grant(RELAY_GUEST, Role::Guest)),
    ) {
        (Some(host), Some(guest)) => Ok([host, guest]),
        _ => Err(ServerError::Config("no randomness available".to_owned())),
    }
}

impl Harness {
    pub fn relay_frame(&self, from: u8, bytes: &[u8]) -> bool {
        let _guard = self.runtime.enter();
        let io = self.relay_socket.io();
        let mut datagram = bytes.to_vec();
        let consumed = !matches!(
            self.state
                .relay
                .segment(io, relay_source(from), None, &mut datagram),
            Segment::Quic
        );
        self.state.relay.flush(io);
        consumed
    }

    pub fn relay_bind(&self, from: u8, guest: bool) {
        let token = &self.relay_tokens[usize::from(guest)];
        let token_id = token_id(token);
        let cookie = self
            .state
            .relay
            .current_cookie(relay_source(from), &token_id);
        let bind = Frame::Bind {
            version: PROTOCOL_VERSION,
            token_id,
            cookie,
            mac: bind_mac(token, &token_id, &cookie),
        };
        self.relay_frame(from, &bind.encode());
    }

    pub fn relay_bound(&self) -> usize {
        self.state.relay.bound_peers()
    }
}
