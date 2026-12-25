mod blob;
mod blob_limits;
#[path = "../common/mod.rs"]
mod common;
mod datagrams;
mod mtu;
mod rejection;

use bytes::Bytes;
use common::{TIMEOUT, connected_pair, hello};
use coroom_transport::proto::control::{ControlMessage, Role};
use coroom_transport::proto::media::ObjectHeader;
use coroom_transport::{EndpointOptions, Path};

#[tokio::test]
async fn peers_connect_with_raw_public_keys() {
    let (host, host_conn, guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    assert_eq!(guest_conn.peer_key(), Some(host.identity.public_key()));
    assert_eq!(host_conn.peer_key(), Some(guest.identity.public_key()));
    assert_eq!(guest_conn.path(), Path::Direct);

    let certs = guest_conn
        .quinn()
        .peer_identity()
        .and_then(|identity| {
            identity
                .downcast::<Vec<rustls::pki_types::CertificateDer<'static>>>()
                .ok()
        })
        .expect("TLS identity");
    assert_eq!(
        certs[0].as_ref(),
        coroom_transport::tls::spki_from_ed25519_key(&host.identity.public_key()).as_slice()
    );

    let data = guest_conn
        .quinn()
        .handshake_data()
        .and_then(|data| data.downcast::<quinn::crypto::rustls::HandshakeData>().ok())
        .expect("handshake data");
    assert_eq!(data.protocol.as_deref(), Some(&b"coroom-p2p/1"[..]));

    let accept = {
        let host_conn = host_conn.clone();
        let host_hello = hello(&host, Role::Host);
        tokio::spawn(async move { host_conn.accept_control(host_hello).await })
    };
    let mut guest_control = guest_conn
        .open_control(hello(&guest, Role::Guest))
        .await
        .expect("control");
    let mut host_control = accept.await.expect("task").expect("control");
    assert_eq!(
        host_control.peer_hello().identity_pk,
        guest.identity.public_key()
    );
    assert_eq!(
        guest_control.peer_hello().identity_pk,
        host.identity.public_key()
    );
    for kbps in 0..50 {
        guest_control
            .sender
            .send(&ControlMessage::TargetBitrate { kbps })
            .expect("send");
    }
    for kbps in 0..50 {
        let message = tokio::time::timeout(TIMEOUT, host_control.receiver.recv())
            .await
            .expect("in time")
            .expect("message");
        assert_eq!(message, Some(ControlMessage::TargetBitrate { kbps }));
    }
    host_control
        .sender
        .send(&ControlMessage::Bye)
        .expect("send");
    assert_eq!(
        tokio::time::timeout(TIMEOUT, guest_control.receiver.recv())
            .await
            .expect("in time")
            .expect("message"),
        Some(ControlMessage::Bye)
    );

    assert!(
        guest_conn.max_packet() >= ObjectHeader::MAX_PACKET,
        "max_packet = {}",
        guest_conn.max_packet()
    );
    let datagram = Bytes::from(vec![7u8; ObjectHeader::MAX_PACKET]);
    host_conn.send_datagram(datagram.clone()).expect("datagram");
    let received = tokio::time::timeout(TIMEOUT, guest_conn.read_datagram())
        .await
        .expect("in time")
        .expect("datagram");
    assert_eq!(received, datagram);
}
