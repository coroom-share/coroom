#[path = "../common/mod.rs"]
mod common;

mod pacing;
mod packets;
mod probe;
mod probe_pacing;
mod receiver;
mod receiver_loss;
mod receiver_misc;
mod round_trip;
mod short_rtt;
mod stall;
mod throughput;

use std::time::Duration;

use common::{Peer, Run, TIMEOUT, connected_pair, frame_payload, percentile, transmit};
use coroom_testkit::timing_assert;
use coroom_transport::lossy::{LossyConfig, UdpLossy};
use coroom_transport::{EndpointOptions, PeerConnection};

const FRAMES: u32 = 120;

static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const SIZE: usize = 20 * 1024;

pub(crate) fn check_payloads(run: &Run) {
    for (frame, _) in &run.frames {
        assert_eq!(
            frame.payload,
            frame_payload(frame.group, SIZE),
            "group {}",
            frame.group
        );
    }
}

pub(crate) fn summary(label: &str, run: &Run) {
    let latencies: Vec<Duration> = run.frames.iter().map(|(_, latency)| *latency).collect();
    eprintln!(
        "{label}: {} of {FRAMES} frames; latency p50 {:?} p95 {:?} max {:?}; max gap {:?}; \
         FEC {} NACK {} ({} sent) dropped {} keyframes requested {}; lost objects {}; invalid {} late {} \
         surplus {}",
        run.frames.len(),
        percentile(&latencies, 0.5),
        percentile(&latencies, 0.95),
        percentile(&latencies, 1.0),
        run.max_gap,
        run.stats.recovered_fec,
        run.stats.recovered_nack,
        run.stats.nacks,
        run.stats.dropped,
        run.keyframe_requests,
        run.stats.lost_objects,
        run.stats.invalid,
        run.stats.late,
        run.stats.surplus,
    );
}

pub(crate) async fn proxied_pair(
    options: EndpointOptions,
    config: LossyConfig,
) -> (UdpLossy, Peer, PeerConnection, Peer, PeerConnection) {
    let host = common::peer(options);
    let proxy = UdpLossy::start(host.endpoint.local_addr().expect("address"), config)
        .await
        .expect("proxy");
    let guest = common::peer(options);
    host.endpoint.admit(guest.identity.public_key());
    let accept = {
        let endpoint = host.endpoint.clone();
        tokio::spawn(async move { endpoint.accept_peer().await })
    };
    let guest_conn = tokio::time::timeout(
        TIMEOUT,
        guest
            .endpoint
            .connect_peer(proxy.addr(), host.identity.public_key()),
    )
    .await
    .expect("connection in time")
    .expect("connection through the proxy");
    let host_conn = tokio::time::timeout(TIMEOUT, accept)
        .await
        .expect("accept in time")
        .expect("task");
    (proxy, host, host_conn, guest, guest_conn)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_frame_arrives_without_loss() {
    let _serial = SERIAL.lock().await;
    let (host, host_conn, guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let run = transmit(host_conn, guest_conn, &host, &guest, FRAMES, |_| SIZE, 60).await;
    summary("no loss", &run);
    let groups: Vec<u32> = run.frames.iter().map(|(frame, _)| frame.group).collect();
    assert!(
        run.frames.len() >= FRAMES as usize / 2,
        "{} of {FRAMES} frames: {groups:?}",
        run.frames.len()
    );
    assert!(
        groups.last() >= Some(&(FRAMES - 3)),
        "reaches almost the last frame: {groups:?}"
    );
    timing_assert!(
        groups.last() == Some(&(FRAMES - 1)),
        "the last frame did not arrive: {:?}",
        groups.last()
    );
    assert!(groups.is_sorted(), "in order: {groups:?}");
    check_payloads(&run);
    timing_assert!(
        run.stats.dropped <= 1 && run.frames.len() + run.stats.dropped as usize == FRAMES as usize,
        "{} of {FRAMES} frames, {} dropped",
        run.frames.len(),
        run.stats.dropped
    );
    timing_assert!(
        run.max_gap < Duration::from_millis(100),
        "gap of {:?} without a frame",
        run.max_gap
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fec_and_nack_survive_loss_and_jitter() {
    let _serial = SERIAL.lock().await;
    let (proxy, host, host_conn, guest, guest_conn) =
        proxied_pair(EndpointOptions::default(), LossyConfig::contract()).await;
    let run = transmit(host_conn, guest_conn, &host, &guest, FRAMES, |_| SIZE, 60).await;
    summary("2 % / 10 ± 5 ms", &run);
    eprintln!(
        "proxy: {} forwarded, {} dropped",
        proxy.stats().forwarded(),
        proxy.stats().dropped()
    );
    let got: std::collections::HashSet<u32> = run.frames.iter().map(|(f, _)| f.group).collect();
    let missing: Vec<u32> = (0..FRAMES).filter(|g| !got.contains(g)).collect();
    eprintln!("lost groups: {missing:?}");
    assert!(proxy.stats().dropped() > 0, "the proxy must drop something");
    check_payloads(&run);
    let delivered = run.frames.len() as f64 / f64::from(FRAMES);
    assert!(delivered >= 0.5, "delivered {:.1} %", delivered * 100.0);
    timing_assert!(delivered >= 0.98, "delivered {:.1} %", delivered * 100.0);
    timing_assert!(
        run.max_gap <= Duration::from_millis(100),
        "gap of {:?} without a frame",
        run.max_gap
    );
    assert!(
        run.stats.recovered_fec + run.stats.recovered_nack > 0,
        "something had to be recovered: {:?}",
        run.stats
    );
}
