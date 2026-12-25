use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::common::{TIMEOUT, connected_pair};
use coroom_transport::bulk::{BULK_FLOOR_KBPS, BulkPacer};
use coroom_transport::quic::{read_blob, write_paced};
use coroom_transport::{EndpointOptions, TransportError};

const STALL: Duration = Duration::from_millis(300);

#[tokio::test]
async fn a_blob_is_read_whole_or_not_at_all() {
    let (_host, host_conn, _guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let data: Vec<u8> = (0..150_000u32).map(|i| (i % 251) as u8).collect();

    let (mut send, _recv) = guest_conn.open_blob().await.expect("stream");
    send.write_all(&data).await.expect("body");
    let (_reply, mut recv) = host_conn.accept_blob().await.expect("blob stream");
    let mut steps = Vec::new();
    let read = read_blob(&mut recv, data.len(), TIMEOUT, |got| steps.push(got))
        .await
        .expect("the whole blob");
    assert_eq!(read, data);
    assert_eq!(steps, [65_536, 131_072, 150_000], "a piece at a time");

    let (mut send, _recv) = guest_conn.open_blob().await.expect("stream");
    send.write_all(&data[..40_000]).await.expect("a part");
    let (_reply, mut recv) = host_conn.accept_blob().await.expect("blob stream");
    let started = Instant::now();
    let stalled = read_blob(&mut recv, data.len(), STALL, |_| {}).await;
    assert!(
        matches!(stalled, Err(TransportError::Timeout("blob"))),
        "{stalled:?}"
    );
    assert!(started.elapsed() >= STALL);

    let (mut send, _recv) = guest_conn.open_blob().await.expect("stream");
    send.write_all(&data[..40_000]).await.expect("a part");
    send.finish().expect("finish");
    let (_reply, mut recv) = host_conn.accept_blob().await.expect("blob stream");
    let short = read_blob(&mut recv, data.len(), TIMEOUT, |_| {}).await;
    assert!(
        matches!(short, Err(ref err) if !matches!(err, TransportError::Timeout(_))),
        "{short:?}"
    );
}

#[tokio::test]
async fn a_paced_write_gives_up_on_a_peer_that_stops_reading() {
    let (_host, host_conn, _guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let pacer = Mutex::new(BulkPacer::new(Instant::now()));
    let data = vec![7u8; 6 << 20];
    let (mut send, _recv) = guest_conn.open_blob().await.expect("stream");
    send.write_all(&[1]).await.expect("first byte");
    let (_reply, _unread) = host_conn.accept_blob().await.expect("blob stream");
    let mut most = 0;
    let window = 2 * 1024 * 1024 * 8 / u64::from(BULK_FLOOR_KBPS) / 1000;
    let wrote = tokio::time::timeout(
        Duration::from_secs(window) + TIMEOUT,
        write_paced(&guest_conn, &mut send, &data, &pacer, STALL, |sent| {
            most = sent
        }),
    )
    .await
    .expect("it does not wait for ever");
    assert!(
        matches!(wrote, Err(TransportError::Timeout("blob"))),
        "{wrote:?}"
    );
    assert!(most > 0 && most < data.len(), "{most}");
}
