use std::net::SocketAddr;
use std::time::Duration;

use bytes::Bytes;
use coroom_transport::connect::{Established, virtual_addr};
use coroom_transport::crypto::Identity;
use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::control::{Hello, Role};
use coroom_transport::proto::media::{ObjectHeader, Track};
use coroom_transport::proto::signal::{HOST_PEER_ID, SignalMessage};
use coroom_transport::relay::{BindingState, RelayBinding};
use coroom_transport::{Connector, Path, PeerConnection};

use crate::support::{Client, TIMEOUT, relay_info};

pub fn video_object(group: u32, index: u16, count: u16, payload: usize) -> Bytes {
    let header = ObjectHeader {
        track: Track::Video,
        flags: if index + 1 == count {
            ObjectHeader::LAST_OBJECT
        } else {
            0
        },
        group,
        object: index,
        object_count: count,
        payload_len: payload as u16,
        epoch_hint: 1,
    };
    let mut bytes = header.to_bytes().to_vec();
    bytes.resize(bytes.len() + payload, 0x5A);
    Bytes::from(bytes)
}

pub fn object(group: u32, index: u16, count: u16) -> Bytes {
    let mut bytes = video_object(group, index, count, 3).to_vec();
    let payload = bytes.len() - 3;
    bytes[payload..].copy_from_slice(&[group as u8, index as u8, 0xAA]);
    Bytes::from(bytes)
}

pub fn hello(identity: &Identity, role: Role) -> Hello {
    Hello {
        protocol_version: PROTOCOL_VERSION,
        identity_pk: identity.public_key(),
        role,
    }
}

pub async fn bind(client: &Client, token: SignalMessage) -> RelayBinding {
    tokio::time::timeout(
        TIMEOUT,
        client
            .endpoint
            .bind_relay(relay_info(client, token).params()),
    )
    .await
    .expect("binding in time")
    .expect("binding")
}

pub async fn relayed(
    host: &Client,
    guest: &Client,
    peer: u32,
    force_relay: bool,
) -> (PeerConnection, Established) {
    let host_candidates = vec![host.endpoint.local_addr().expect("address")];
    let host_connector = Connector::new(host.endpoint.clone());
    let from_host =
        host_connector.connect(guest.identity.public_key(), &[], Some(virtual_addr(peer)));
    let guest_connector = Connector::new(guest.endpoint.clone()).force_relay(force_relay);
    let candidates: &[SocketAddr] = if force_relay { &host_candidates } else { &[] };
    let from_guest = guest_connector.connect(
        host.identity.public_key(),
        candidates,
        Some(virtual_addr(HOST_PEER_ID)),
    );
    let (host_side, guest_side) =
        tokio::time::timeout(TIMEOUT, async { tokio::join!(from_host, from_guest) })
            .await
            .expect("connections in time");
    let host_side = host_side.expect("the host connects through the relay");
    let guest_side = guest_side.expect("the guest connects through the relay");
    assert_eq!(host_side.path, Path::Relayed);
    assert_eq!(guest_side.path, Path::Relayed);
    (host_side.connection, guest_side)
}

pub async fn datagram(connection: &PeerConnection) -> Bytes {
    tokio::time::timeout(TIMEOUT, connection.read_datagram())
        .await
        .expect("datagram in time")
        .expect("datagram")
}

pub async fn lost(binding: &RelayBinding, poke: impl Fn()) -> BindingState {
    let mut watch = binding.watch();
    let deadline = tokio::time::Instant::now() + TIMEOUT;
    loop {
        let state = *watch.borrow_and_update();
        if matches!(state, BindingState::Lost(_)) {
            return state;
        }
        poke();
        let _ = tokio::time::timeout_at(
            deadline.min(tokio::time::Instant::now() + Duration::from_millis(100)),
            watch.changed(),
        )
        .await;
        assert!(
            tokio::time::Instant::now() < deadline,
            "the relay should drop the binding"
        );
    }
}
