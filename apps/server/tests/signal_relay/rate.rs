use std::time::{Duration, Instant};

use crate::media::{bind, relayed, video_object};
use crate::support::{client, room, start_server};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement"]
async fn relay_forwarding_rate() {
    const RATE_KBPS: u64 = 300_000;
    const PAYLOAD: usize = 1100;
    const SECONDS: u64 = 3;
    let server = start_server().await;
    let mut host = client(&server).await;
    let mut guest = client(&server).await;
    let (_code, host_token, guest_token, peer) = room(&mut host, &mut guest).await;
    let _host_binding = bind(&host, host_token).await;
    let _guest_binding = bind(&guest, guest_token).await;
    let (host_relay, guest_side) = relayed(&host, &guest, peer, false).await;
    let guest_relay = guest_side.connection;
    host_relay.set_target_kbps(RATE_KBPS as u32);
    guest_relay.set_target_kbps(RATE_KBPS as u32);
    let datagram_len = video_object(0, 0, 1, PAYLOAD).len() as u64;
    let per_ms = (RATE_KBPS * 1000 / 8 / 1000 / datagram_len).max(1);
    let reader = {
        let guest_relay = guest_relay.clone();
        tokio::spawn(async move {
            let mut bytes = 0u64;
            let mut first = None;
            let mut last = Instant::now();
            while let Ok(Ok(datagram)) =
                tokio::time::timeout(Duration::from_millis(500), guest_relay.read_datagram()).await
            {
                first.get_or_insert_with(Instant::now);
                last = Instant::now();
                bytes += datagram.len() as u64;
            }
            (bytes, first.map(|first| last - first))
        })
    };
    let start = Instant::now();
    let mut sent = 0u64;
    let mut dropped = 0u64;
    let mut tick = tokio::time::interval(Duration::from_millis(1));
    let mut group = 0u32;
    while start.elapsed() < Duration::from_secs(SECONDS) {
        tick.tick().await;
        for index in 0..per_ms {
            let datagram = video_object(group, index as u16, per_ms as u16, PAYLOAD);
            match host_relay.send_datagram(datagram) {
                Ok(()) => sent += datagram_len,
                Err(_) => dropped += 1,
            }
        }
        group += 1;
    }
    let elapsed = start.elapsed().as_secs_f64();
    let (received, span) = reader.await.expect("reader");
    let span = span.map_or(elapsed, |span| span.as_secs_f64());
    println!(
        "sent {:.1} Mbit/s ({dropped} not sent), received {:.1} Mbit/s ({:.1} % of what was sent)",
        sent as f64 * 8.0 / elapsed / 1e6,
        received as f64 * 8.0 / span / 1e6,
        received as f64 * 100.0 / sent.max(1) as f64
    );
    server.stop().await;
}
