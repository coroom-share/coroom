use coroom_transport::proto::control::{ControlMessage, Role};
use coroom_transport::proto::media::ObjectHeader;
use coroom_transport::{ControlStream, PeerConnection};

use crate::media::{datagram, hello, object};
use crate::support::{Client, TIMEOUT};

pub struct Link<'a> {
    pub guest: &'a Client,
    pub host_side: &'a PeerConnection,
    pub guest_side: &'a PeerConnection,
}

pub async fn exchange(host: &Client, a: Link<'_>, b: Link<'_>) -> [ControlStream; 4] {
    let accept = |link: &Link<'_>| {
        let (host_side, host_hello) = (link.host_side.clone(), hello(&host.identity, Role::Host));
        tokio::spawn(async move { host_side.accept_control(host_hello).await })
    };
    let (accept_a, accept_b) = (accept(&a), accept(&b));
    let mut control_a = a
        .guest_side
        .open_control(hello(&a.guest.identity, Role::Guest))
        .await
        .expect("control A");
    let control_b = b
        .guest_side
        .open_control(hello(&b.guest.identity, Role::Guest))
        .await
        .expect("control B");
    assert_eq!(control_a.peer_hello().role, Role::Host);
    let host_control_a = tokio::time::timeout(TIMEOUT, accept_a)
        .await
        .expect("in time")
        .expect("task")
        .expect("A's control on the host");
    let mut host_control_b = tokio::time::timeout(TIMEOUT, accept_b)
        .await
        .expect("in time")
        .expect("task")
        .expect("B's control on the host");
    assert_eq!(
        host_control_a.peer_hello().identity_pk,
        a.guest.identity.public_key()
    );

    for index in 0..3 {
        a.host_side
            .send_datagram(object(7, index, 3))
            .expect("datagram to A");
    }
    b.host_side
        .send_datagram(object(8, 0, 1))
        .expect("datagram to B");
    let mut got = Vec::new();
    for _ in 0..3 {
        got.push(ObjectHeader::parse(&datagram(a.guest_side).await).expect("header"));
    }
    got.sort_by_key(|header| header.object);
    assert!(got.iter().all(|header| header.group == 7), "{got:?}");
    assert_eq!(datagram(b.guest_side).await, object(8, 0, 1));
    b.guest_side
        .send_datagram(object(1, 0, 1))
        .expect("datagram");
    assert_eq!(datagram(b.host_side).await, object(1, 0, 1));

    host_control_a
        .sender
        .send(&ControlMessage::TargetBitrate { kbps: 8000 })
        .expect("send");
    assert_eq!(
        tokio::time::timeout(TIMEOUT, control_a.receiver.recv())
            .await
            .expect("in time")
            .expect("message"),
        Some(ControlMessage::TargetBitrate { kbps: 8000 })
    );
    control_b
        .sender
        .send(&ControlMessage::Ping { t: 5 })
        .expect("send");
    assert_eq!(
        tokio::time::timeout(TIMEOUT, host_control_b.receiver.recv())
            .await
            .expect("in time")
            .expect("message"),
        Some(ControlMessage::Ping { t: 5 })
    );

    let big: Vec<u8> = (0..400_000u32).map(|i| i as u8).collect();
    let receiver = {
        let guest_side = a.guest_side.clone();
        tokio::spawn(async move {
            let mut stream = guest_side.quinn().accept_uni().await.expect("stream");
            stream.read_to_end(1 << 20).await.expect("read")
        })
    };
    let mut stream = a.host_side.quinn().open_uni().await.expect("stream");
    stream.write_all(&big).await.expect("write");
    stream.finish().expect("finish");
    let received = tokio::time::timeout(TIMEOUT, receiver)
        .await
        .expect("in time")
        .expect("task");
    assert!(received == big, "the stream arrives whole");
    [control_a, control_b, host_control_a, host_control_b]
}
