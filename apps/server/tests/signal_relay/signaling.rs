use coroom_transport::proto::signal::{ErrorCode, HOST_PEER_ID, SignalMessage};

use crate::support::{Client, RELAY_MAX_KBPS, Running, client, health, next, room, start_server};

async fn join(joiner: &mut Client, code: &str) -> SignalMessage {
    joiner
        .signal
        .send(&SignalMessage::JoinRoom {
            code: code.to_owned(),
            identity_pk: joiner.identity.public_key(),
            key_package: Vec::new(),
        })
        .await
        .expect("JoinRoom");
    next(joiner).await
}

async fn the_room_admits_two_guests_at_most(server: &Running, code: &str) -> [Client; 2] {
    let mut second = client(server).await;
    let mut third = client(server).await;
    let reply = join(&mut second, code).await;
    assert!(matches!(reply, SignalMessage::Joined { .. }), "{reply:?}");
    let reply = join(&mut third, code).await;
    assert!(
        matches!(
            reply,
            SignalMessage::Error {
                code: ErrorCode::RoomFull,
                ..
            }
        ),
        "{reply:?}"
    );
    [second, third]
}

async fn send(client: &Client, message: SignalMessage) {
    client.signal.send(&message).await.expect("send");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn signaling_creates_joins_and_relays_messages() {
    let server = start_server().await;
    let mut host = client(&server).await;
    let mut guest = client(&server).await;
    for client in [&host, &guest] {
        let local = client.endpoint.local_addr().expect("address");
        assert_eq!(client.signal.observed(), local);
    }

    let (code, host_token, guest_token, guest_id) = room(&mut host, &mut guest).await;
    for token in [&host_token, &guest_token] {
        assert!(
            matches!(
                token,
                SignalMessage::RelayToken {
                    max_kbps: RELAY_MAX_KBPS,
                    ..
                }
            ),
            "the relay announces its limit: {token:?}"
        );
    }
    assert_eq!(health(&server).await["rooms"], 1);

    let welcome = |from_peer| SignalMessage::Mls {
        from_peer,
        to_peer: Some(guest_id),
        payload: b"welcome".to_vec(),
    };
    send(&host, welcome(99)).await;
    assert_eq!(next(&mut guest).await, welcome(HOST_PEER_ID));
    let commit = |from_peer| SignalMessage::Mls {
        from_peer,
        to_peer: None,
        payload: b"commit".to_vec(),
    };
    send(&guest, commit(99)).await;
    assert_eq!(next(&mut host).await, commit(guest_id));

    let host_candidates = vec![host.endpoint.local_addr().expect("address")];
    let candidates = |from_peer| SignalMessage::Candidates {
        from_peer,
        to_peer: guest_id,
        addrs: host_candidates.clone(),
    };
    send(&host, candidates(0)).await;
    assert_eq!(next(&mut guest).await, candidates(HOST_PEER_ID));
    let addrs = vec![guest.signal.observed()];
    send(
        &guest,
        SignalMessage::Candidates {
            from_peer: 0,
            to_peer: HOST_PEER_ID,
            addrs,
        },
    )
    .await;
    let SignalMessage::Candidates { from_peer, .. } = next(&mut host).await else {
        panic!("expected Candidates");
    };
    assert_eq!(from_peer, guest_id);

    send(
        &host,
        SignalMessage::Candidates {
            from_peer: 0,
            to_peer: 42,
            addrs: Vec::new(),
        },
    )
    .await;
    assert!(matches!(
        next(&mut host).await,
        SignalMessage::Error {
            code: ErrorCode::PeerNotFound,
            ..
        }
    ));

    let _joiners = the_room_admits_two_guests_at_most(&server, &code).await;

    guest.signal.close();
    loop {
        match next(&mut host).await {
            SignalMessage::PeerLeft { peer_id } if peer_id == guest_id => break,
            _ => continue,
        }
    }
    server.stop().await;
}
