mod common;

use std::process::Command;
use std::time::Duration;

use common::{connected_pair, percentile, transmit};
use coroom_transport::EndpointOptions;

fn netem_active() -> bool {
    Command::new("tc")
        .args(["qdisc", "show", "dev", "lo"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).contains("netem"))
        .unwrap_or(false)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn netem_media_never_freezes_more_than_100_ms() {
    if !netem_active() {
        eprintln!("no netem on lo: test skipped (see tools/netem.sh)");
        return;
    }
    let (host, host_conn, guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let run = transmit(host_conn, guest_conn, &host, &guest, 300, |_| 20 * 1024, 60).await;
    let latencies: Vec<Duration> = run.frames.iter().map(|(_, latency)| *latency).collect();
    eprintln!(
        "netem: {} of 300; latency p50 {:?} p95 {:?}; max gap {:?}; {:?}",
        run.frames.len(),
        percentile(&latencies, 0.5),
        percentile(&latencies, 0.95),
        run.max_gap,
        run.stats
    );
    assert!(!run.frames.is_empty(), "no frame arrived");
    coroom_testkit::timing_assert!(
        run.frames.len() >= 294,
        "delivered {} of 300",
        run.frames.len()
    );
    coroom_testkit::timing_assert!(
        run.max_gap <= Duration::from_millis(100),
        "gap of {:?} without a frame",
        run.max_gap
    );
}
