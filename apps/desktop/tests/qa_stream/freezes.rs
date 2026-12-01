use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use coroom_session::Session;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::Stage;
use coroom_session::remote::RemoteSession;
use coroom_transport::lossy::LossyConfig;

use crate::common::TestServer;
use crate::env_or;
use crate::sessions::{behind_proxy, guest, host, room_code, without_candidates};
use crate::watch::{Seen, advance, line};

const WIFI: LossyConfig = LossyConfig {
    loss: 0.01,
    delay: Duration::from_millis(5),
    jitter: Duration::from_millis(5),
    rate_bps: None,
    queue_limit: Duration::from_millis(200),
    seed: 3,
    outages: None,
};

pub fn run() {
    let minutes: u64 = env_or("QA_MINUTES", 3);
    let server = TestServer::start();
    for lossy in [false, true] {
        let label = if lossy {
            "1 % loss, 5 ± 5 ms"
        } else {
            "clean network"
        };
        let (proxy, host_config, guest_config) = if lossy {
            let (proxy, host_config) = behind_proxy(&server, WIFI);
            (Some(proxy), host_config, without_candidates(&server))
        } else {
            (None, server.config(), server.config())
        };
        let mut host = host(host_config, 1920, 1080, 60, EncoderSet::probe());
        let code = room_code(&host).expect("room");
        let seen = Seen::default();
        let mut viewer = guest(guest_config, &code, None, DecoderSet::probe(), &seen);
        advance(&host, &viewer, &seen, 60, None, Duration::from_secs(20)).expect("start");
        let started = Instant::now();
        let frames = collect(&viewer, started, Duration::from_secs(minutes * 60));
        let ended = Instant::now();
        let alive = !viewer.is_finished() && !host.is_finished();
        report(&format!("{label}, {minutes} min"), &frames, started, ended);
        println!("QA   still alive: {alive} · {}", line(&viewer.summary()));
        viewer.close();
        host.close();
        drop(proxy);
    }
}

fn collect(viewer: &RemoteSession, started: Instant, length: Duration) -> Vec<(Instant, Duration)> {
    let mut collected: HashMap<u64, (Instant, Duration)> = HashMap::new();
    let deadline = started + length;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_secs(20).min(deadline - Instant::now()));
        for timeline in viewer.ledger().timelines() {
            if let (Some(presented), Some(captured)) =
                (timeline.at(Stage::Presented), timeline.at(Stage::Captured))
            {
                collected.insert(
                    timeline.frame_id,
                    (presented, presented.saturating_duration_since(captured)),
                );
            }
        }
    }
    let ended = Instant::now();
    let mut frames: Vec<(Instant, Duration)> = collected
        .into_values()
        .filter(|(presented, _)| *presented >= started && *presented <= ended)
        .collect();
    frames.sort_by_key(|(presented, _)| *presented);
    frames
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn report(label: &str, frames: &[(Instant, Duration)], started: Instant, ended: Instant) {
    let gaps: Vec<Duration> = frames
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].0)
        .collect();
    let over = |limit: u64| {
        gaps.iter()
            .filter(|gap| **gap > Duration::from_millis(limit))
            .count()
    };
    let max_gap = gaps.iter().max().copied().unwrap_or_default();
    let mut latencies: Vec<Duration> = frames.iter().map(|(_, latency)| *latency).collect();
    latencies.sort();
    let pct = |p: f64| {
        latencies
            .get(((latencies.len().saturating_sub(1)) as f64 * p) as usize)
            .copied()
            .unwrap_or_default()
    };
    let mut per_second: BTreeMap<u64, Duration> = BTreeMap::new();
    for (presented, latency) in frames {
        let slot = per_second
            .entry((*presented - started).as_secs())
            .or_default();
        *slot = (*slot).max(*latency);
    }
    let seconds_over = |limit: u64| {
        per_second
            .values()
            .filter(|max| **max > Duration::from_millis(limit))
            .count()
    };
    let mut worst: Vec<(&u64, &Duration)> = per_second.iter().collect();
    worst.sort_by_key(|(_, max)| Reverse(**max));
    let worst: Vec<String> = worst
        .iter()
        .take(5)
        .map(|(second, max)| format!("s{second}: {:.0} ms", millis(**max)))
        .collect();
    println!(
        "QA {label}: {} frames ({:.1} fps) · gaps > 50 ms: {} · > 100 ms: {} · > 500 ms: {} · max {:.0} ms · latency p50 {:.1} / p95 {:.1} / p99 {:.1} / max {:.1} ms · seconds with max > 50 ms: {} · > 100 ms: {} of {} · worst: {}",
        frames.len(),
        frames.len() as f64 / (ended - started).as_secs_f64(),
        over(50),
        over(100),
        over(500),
        millis(max_gap),
        millis(pct(0.5)),
        millis(pct(0.95)),
        millis(pct(0.99)),
        millis(latencies.last().copied().unwrap_or_default()),
        seconds_over(50),
        seconds_over(100),
        per_second.len(),
        worst.join(", ")
    );
}
