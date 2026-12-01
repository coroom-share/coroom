use std::time::Duration;

use coroom_transport::connect::virtual_addr;
use coroom_transport::proto::signal::{ErrorCode, HOST_PEER_ID, SignalMessage};
use coroom_transport::relay::{BindingState, RelayParams};

use crate::exchange::{Link, exchange};
use crate::media::{bind, datagram, lost, object, relayed};
use crate::support::{client, health, next, room, start_server};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_relay_forwards_end_to_end_connections_without_terminating_them() {
    let server = start_server().await;
    let mut host = client(&server).await;
    let mut guest_a = client(&server).await;
    let mut guest_b = client(&server).await;

    let (code, host_token, token_a, peer_a) = room(&mut host, &mut guest_a).await;
    guest_b
        .signal
        .send(&SignalMessage::JoinRoom {
            code,
            identity_pk: guest_b.identity.public_key(),
            key_package: Vec::new(),
        })
        .await
        .expect("JoinRoom");
    let SignalMessage::Joined {
        your_peer_id: peer_b,
        ..
    } = next(&mut guest_b).await
    else {
        panic!("B did not join");
    };
    assert_ne!(peer_a, peer_b);
    let token_b = next(&mut guest_b).await;

    let host_binding = bind(&host, host_token).await;
    let binding_a = bind(&guest_a, token_a).await;
    let binding_b = bind(&guest_b, token_b).await;
    assert_eq!(
        host_binding.state(),
        BindingState::Bound { peer: HOST_PEER_ID }
    );
    assert_eq!(binding_a.state(), BindingState::Bound { peer: peer_a });
    assert_eq!(binding_b.state(), BindingState::Bound { peer: peer_b });
    let relay_addr = host_binding.relay().expect("relay address");
    assert_eq!(relay_addr.port(), server.udp.port());

    let (host_a, guest_a_side) = relayed(&host, &guest_a, peer_a, false).await;
    let (host_b, guest_b_side) = relayed(&host, &guest_b, peer_b, true).await;
    assert_eq!(
        guest_b_side.relay_reason.as_deref(),
        Some("relay use was requested")
    );
    let (relay_a, relay_b) = (guest_a_side.connection, guest_b_side.connection);
    assert_eq!(host_a.peer_key(), Some(guest_a.identity.public_key()));
    assert_eq!(host_b.peer_key(), Some(guest_b.identity.public_key()));
    assert_eq!(relay_a.peer_key(), Some(host.identity.public_key()));
    assert_eq!(relay_a.remote_address(), relay_addr);
    assert_eq!(host_a.remote_address(), relay_addr);

    let link_a = Link {
        guest: &guest_a,
        host_side: &host_a,
        guest_side: &relay_a,
    };
    let link_b = Link {
        guest: &guest_b,
        host_side: &host_b,
        guest_side: &relay_b,
    };
    let _controls = exchange(&host, link_a, link_b).await;

    guest_b.endpoint.admit(guest_a.identity.public_key());
    let between = tokio::time::timeout(
        Duration::from_secs(2),
        guest_a
            .endpoint
            .connect_peer(virtual_addr(peer_b), guest_b.identity.public_key()),
    )
    .await;
    assert!(
        !matches!(between, Ok(Ok(_))),
        "a guest must not reach another one through the relay"
    );

    let health = health(&server).await;
    assert!(
        health["relay_bytes"].as_u64().unwrap_or(0) > 400_000,
        "{health}"
    );
    assert_eq!(health["rooms"], 1);

    let bogus = RelayParams {
        addr: relay_addr,
        token: vec![0; 32],
    };
    let other = client(&server).await;
    assert!(other.endpoint.bind_relay(bogus).await.is_err());

    host.signal
        .send(&SignalMessage::Kick { peer_id: peer_b })
        .await
        .expect("Kick");
    let state = lost(&binding_b, || {
        let _ = relay_b.send_datagram(object(2, 0, 1));
    })
    .await;
    assert!(matches!(state, BindingState::Lost(_)), "{state:?}");
    let _ = host_b.send_datagram(object(9, 0, 1));
    let after = tokio::time::timeout(Duration::from_millis(500), relay_b.read_datagram()).await;
    assert!(
        after.is_err(),
        "nothing reaches B after the kick: {after:?}"
    );
    host_a.send_datagram(object(10, 0, 1)).expect("datagram");
    assert_eq!(datagram(&relay_a).await, object(10, 0, 1));

    host.signal.close();
    loop {
        match next(&mut guest_a).await {
            SignalMessage::Error {
                code: ErrorCode::RoomClosed,
                ..
            } => break,
            _ => continue,
        }
    }
    let state = lost(&binding_a, || {
        let _ = relay_a.send_datagram(object(3, 0, 1));
    })
    .await;
    assert!(matches!(state, BindingState::Lost(_)), "{state:?}");
    drop(host_binding);
    server.stop().await;
}
