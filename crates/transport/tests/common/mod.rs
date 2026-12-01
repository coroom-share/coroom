#![allow(dead_code)]

use std::net::SocketAddr;
use std::time::Duration;

use coroom_transport::crypto::Identity;
use coroom_transport::media::CompleteFrame;
use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::control::{Hello, Role};
use coroom_transport::{Endpoint, EndpointOptions, PeerConnection};

mod transmit;

#[allow(unused_imports)]
pub use transmit::{transmit, transmit_with};

pub const TIMEOUT: Duration = Duration::from_secs(20);

pub fn localhost() -> SocketAddr {
    "127.0.0.1:0".parse().expect("address")
}

pub struct Peer {
    pub identity: Identity,
    pub endpoint: Endpoint,
}

pub fn peer(options: EndpointOptions) -> Peer {
    let identity = Identity::generate().expect("identity");
    let endpoint = Endpoint::bind(&identity, Some(localhost()), options).expect("endpoint");
    Peer { identity, endpoint }
}

pub fn hello(peer: &Peer, role: Role) -> Hello {
    Hello {
        protocol_version: PROTOCOL_VERSION,
        identity_pk: peer.identity.public_key(),
        role,
    }
}

pub async fn connected_pair(
    options: EndpointOptions,
    via: Option<SocketAddr>,
) -> (Peer, PeerConnection, Peer, PeerConnection) {
    let host = peer(options);
    let guest = peer(options);
    host.endpoint.admit(guest.identity.public_key());
    let target = via.unwrap_or_else(|| host.endpoint.local_addr().expect("address"));
    let accept = {
        let endpoint = host.endpoint.clone();
        tokio::spawn(async move { endpoint.accept_peer().await })
    };
    let guest_conn = tokio::time::timeout(
        TIMEOUT,
        guest
            .endpoint
            .connect_peer(target, host.identity.public_key()),
    )
    .await
    .expect("connection in time")
    .expect("connection");
    let host_conn = tokio::time::timeout(TIMEOUT, accept)
        .await
        .expect("acceptance in time")
        .expect("task");
    (host, host_conn, guest, guest_conn)
}

#[derive(Debug)]
pub struct Run {
    pub frames: Vec<(CompleteFrame, Duration)>,
    pub max_gap: Duration,
    pub stats: coroom_transport::media::ReceiverStats,
    pub keyframe_requests: usize,
}

pub fn frame_payload(group: u32, len: usize) -> Vec<u8> {
    let mut payload: Vec<u8> = (0..len)
        .map(|i| (i as u32).wrapping_mul(2_654_435_761).wrapping_add(group) as u8)
        .collect();
    let n = len.min(4);
    payload[..n].copy_from_slice(&group.to_be_bytes()[..n]);
    payload
}

pub fn percentile(values: &[Duration], p: f64) -> Duration {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let index = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[index]
}
