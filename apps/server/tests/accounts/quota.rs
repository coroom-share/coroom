use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bytes::Bytes;
use coroom_transport::connect::virtual_addr;
use coroom_transport::proto::media::{ObjectHeader, Track};
use coroom_transport::proto::signal::{HOST_PEER_ID, SignalMessage};
use coroom_transport::relay::BindingState;
use coroom_transport::{Connector, RelayInfo};
use http::Method;
use serde_json::Value;

use crate::common::{TIMEOUT, next_matching, start};
use crate::{create_room, raw, send};

fn object(group: u32, index: u16, count: u16, len: usize) -> Bytes {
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
        payload_len: len as u16,
        epoch_hint: 0,
    };
    let mut bytes = header.to_bytes().to_vec();
    bytes.extend(std::iter::repeat_n(0xa5, len));
    Bytes::from(bytes)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_monthly_quota_cuts_the_relay_and_new_rooms_go_direct() {
    let server = start(|config| config.relay_quota_gb_per_month = 0.000_1).await;
    let admin = server.admin().await;
    let (ana_id, ana) = server.user(&admin, "ana").await;
    let (bea_id, bea) = server.user(&admin, "bea").await;
    let (ana_endpoint, mut ana_signal) = server.signal(&ana_id, &ana.token).await;
    let (bea_endpoint, mut bea_signal) = server.signal(&bea_id, &bea.token).await;

    let code = create_room(&mut ana_signal, &ana_id, "Room").await;
    let relay_info = |addr: SocketAddr| {
        move |message: SignalMessage| match message {
            SignalMessage::RelayToken { token, max_kbps } => Some(RelayInfo {
                addr,
                token,
                max_kbps,
            }),
            _ => None,
        }
    };
    let ana_server = ana_signal.server_addr();
    let host_relay = next_matching(&mut ana_signal, relay_info(ana_server)).await;
    let guest_peer = next_matching(&mut ana_signal, |message| match message {
        SignalMessage::PeerJoined { peer_id, .. } => Some(peer_id),
        _ => None,
    });
    let join = SignalMessage::JoinRoom {
        code: code.clone(),
        identity_pk: bea_id.public_key(),
        key_package: Vec::new(),
    };
    send(&bea_signal, join).await;
    let guest_peer = guest_peer.await;
    let bea_server = bea_signal.server_addr();
    let guest_relay = next_matching(&mut bea_signal, relay_info(bea_server)).await;

    let host_binding = ana_endpoint
        .bind_relay(host_relay.params())
        .await
        .expect("host bound to the relay");
    let _guest_binding = bea_endpoint
        .bind_relay(guest_relay.params())
        .await
        .expect("guest bound to the relay");
    let (from_host, from_guest) = (
        Connector::new(ana_endpoint.clone()),
        Connector::new(bea_endpoint.clone()),
    );
    let (host, guest) = tokio::join!(
        from_host.connect(bea_id.public_key(), &[], Some(virtual_addr(guest_peer))),
        from_guest.connect(ana_id.public_key(), &[], Some(virtual_addr(HOST_PEER_ID))),
    );
    let host = host.expect("host through the relay").connection;
    let guest = guest.expect("guest through the relay").connection;

    let cut = Arc::new(AtomicBool::new(false));
    let received = {
        let cut = Arc::clone(&cut);
        tokio::spawn(async move {
            let mut bytes = 0usize;
            let deadline = Instant::now() + TIMEOUT;
            loop {
                match tokio::time::timeout(Duration::from_secs(1), guest.read_datagram()).await {
                    Ok(Ok(datagram)) => bytes += datagram.len(),
                    Ok(Err(_)) => break,
                    Err(_) if cut.load(Ordering::Acquire) || Instant::now() >= deadline => break,
                    Err(_) => {}
                }
            }
            bytes
        })
    };
    let deadline = Instant::now() + TIMEOUT;
    let mut group = 0u32;
    while matches!(host_binding.state(), BindingState::Bound { .. }) && Instant::now() < deadline {
        for index in 0..4 {
            let _ = host.send_datagram(object(group, index, 4, 900));
        }
        group += 1;
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    cut.store(true, Ordering::Release);
    assert!(
        matches!(host_binding.state(), BindingState::Lost(_)),
        "the relay must drop the room once the quota runs out"
    );
    let message = next_matching(&mut ana_signal, |message| match message {
        SignalMessage::QuotaExceeded { message } => Some(message),
        _ => None,
    })
    .await;
    assert!(message.contains("quota"), "{message}");
    next_matching(&mut bea_signal, |message| match message {
        SignalMessage::QuotaExceeded { .. } => Some(()),
        _ => None,
    })
    .await;
    let forwarded = received.await.expect("guest");
    assert!(
        (50_000..110_000).contains(&forwarded),
        "forwarded {forwarded} bytes with a 100 kB quota"
    );

    let usage = server.api_with(&ana.token).usage().await.expect("usage");
    assert!(usage.bytes >= 100_000, "{usage:?}");
    assert_eq!(usage.quota_bytes, Some(100_000));
    let (_, admin_usage) = raw(&admin, Method::GET, "/admin/usage", Value::Null).await;
    assert_eq!(admin_usage["users"][0]["username"], "ana");
    drop(ana_signal);
    let (_endpoint, mut ana_signal) = server.signal(&ana_id, &ana.token).await;
    let create = SignalMessage::CreateRoom {
        identity_pk: ana_id.public_key(),
        name: "Other".to_owned(),
    };
    send(&ana_signal, create).await;
    let relay = next_matching(&mut ana_signal, |message| match message {
        SignalMessage::RelayToken { .. } => Some(true),
        SignalMessage::QuotaExceeded { .. } => Some(false),
        _ => None,
    })
    .await;
    assert!(!relay, "new room without relay");
    server.stop().await;
}
