mod common;

use std::time::Duration;

use common::{percentile, transmit};
use coroom_transport::lossy::{LossyConfig, UdpLossy};
use coroom_transport::{Congestion, EndpointOptions};

const FRAMES: u32 = 600;
const FPS: u32 = 60;

fn size(group: u32) -> usize {
    if group.is_multiple_of(FPS) {
        100 * 1024
    } else {
        20 * 1024
    }
}

struct Row {
    label: String,
    delivered: usize,
    p50: Duration,
    p95: Duration,
    p99: Duration,
    max: Duration,
    gap: Duration,
}

async fn measure(congestion: Congestion, link: LossyConfig, label: &str) -> Row {
    let options = EndpointOptions {
        congestion,
        ..EndpointOptions::default()
    };
    let host = common::peer(options);
    let proxy = UdpLossy::start(host.endpoint.local_addr().expect("address"), link)
        .await
        .expect("proxy");
    let guest = common::peer(options);
    host.endpoint.admit(guest.identity.public_key());
    let accept = {
        let endpoint = host.endpoint.clone();
        tokio::spawn(async move { endpoint.accept_peer().await })
    };
    let guest_conn = guest
        .endpoint
        .connect_peer(proxy.addr(), host.identity.public_key())
        .await
        .expect("connection");
    let host_conn = accept.await.expect("task");
    let run = transmit(host_conn, guest_conn, &host, &guest, FRAMES, size, FPS).await;
    let queue: Vec<Duration> = run
        .frames
        .iter()
        .map(|(_, latency)| latency.saturating_sub(link.delay))
        .collect();
    Row {
        label: format!("{label} {congestion:?}"),
        delivered: run.frames.len(),
        p50: percentile(&queue, 0.50),
        p95: percentile(&queue, 0.95),
        p99: percentile(&queue, 0.99),
        max: percentile(&queue, 1.0),
        gap: run.max_gap,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement spike; run in release with --ignored --nocapture"]
async fn spike_media_controller_versus_bbr() {
    let contract = LossyConfig::contract();
    let bottleneck = LossyConfig {
        rate_bps: Some(20_000_000),
        ..LossyConfig::contract()
    };
    let mut rows = Vec::new();
    for (link, label) in [
        (contract, "2 % 10±5 ms"),
        (bottleneck, "2 % 10±5 ms 20 Mbit/s"),
    ] {
        for congestion in [Congestion::Media, Congestion::Bbr] {
            rows.push(measure(congestion, link, label).await);
        }
    }
    eprintln!("| Link and controller | Delivered | Queue p50 | p95 | p99 | max | Max gap |");
    eprintln!("|---|---:|---:|---:|---:|---:|---:|");
    for row in &rows {
        eprintln!(
            "| {} | {}/{FRAMES} | {:.1} ms | {:.1} ms | {:.1} ms | {:.1} ms | {:.1} ms |",
            row.label,
            row.delivered,
            row.p50.as_secs_f64() * 1e3,
            row.p95.as_secs_f64() * 1e3,
            row.p99.as_secs_f64() * 1e3,
            row.max.as_secs_f64() * 1e3,
            row.gap.as_secs_f64() * 1e3,
        );
        assert!(row.delivered > 0, "{}: no frame arrived", row.label);
        coroom_testkit::timing_assert!(
            row.delivered as f64 >= f64::from(FRAMES) * 0.9,
            "{}: delivered {} of {FRAMES}",
            row.label,
            row.delivered
        );
    }
}
