use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_session::Session;
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::LatencyLedger;
use coroom_session::remote::RemoteSession;
use coroom_transport::lossy::LossyConfig;

use crate::common::{NoisyCapturer, TestServer};
use crate::env_or;
use crate::sessions::{behind_proxy, config, guest, room_code, without_candidates};
use crate::watch::{Seen, advance, line};

pub fn run() {
    let mbps: u64 = env_or("QA_RATE_MBPS", 28);
    let fps: u32 = env_or("QA_FPS", 60);
    let seconds: u64 = env_or("QA_SECONDS", 40);
    let server = TestServer::start();
    let (proxy, host_config) = behind_proxy(
        &server,
        LossyConfig {
            loss: 0.0,
            delay: Duration::from_millis(5),
            jitter: Duration::from_millis(1),
            rate_bps: Some(mbps * 1_000_000),
            queue_limit: Duration::from_millis(4),
            seed: 5,
            outages: None,
        },
    );
    let mut host = RemoteSession::host(
        host_config.identity,
        host_config.config,
        Box::new(NoisyCapturer::new(SyntheticCapturer::new(1920, 1080, fps))),
        EncoderSet::probe(),
        config(1920, 1080, fps, 500_000),
        Arc::new(LatencyLedger::new()),
    );
    host.start().expect("host");
    let code = room_code(&host).expect("room");
    let seen = Seen::default();
    let mut viewer = guest(
        without_candidates(&server),
        &code,
        None,
        DecoderSet::probe(),
        &seen,
    );
    advance(&host, &viewer, &seen, 1, None, Duration::from_secs(30)).expect("first frame");
    let started = Instant::now();
    let mut last_frames = seen.frames();
    let mut last_drops = viewer.summary().drops_total;
    let mut lossy_seconds = Vec::new();
    let mut total_lost_after_5 = 0u64;
    println!("QA {mbps} Mbit/s policed link, noisy 1080p{fps}");
    println!("QA  s   fps      lost  target kbps    link kbps");
    for second in 1..=seconds {
        std::thread::sleep(
            (started + Duration::from_secs(second)).saturating_duration_since(Instant::now()),
        );
        let frames = seen.frames();
        let drops = viewer.summary().drops_total;
        let status = host.guests();
        let target = status.first().and_then(|s| s.target_kbps).unwrap_or(0);
        let link = status.first().and_then(|s| s.link_kbps).unwrap_or(0);
        let lost = drops.saturating_sub(last_drops);
        println!(
            "QA {second:3} {:5} {lost:9} {target:12} {link:12}",
            frames - last_frames
        );
        if lost > 0 {
            lossy_seconds.push(second);
            if second > 5 {
                total_lost_after_5 += lost;
            }
        }
        last_frames = frames;
        last_drops = drops;
    }
    let settled = lossy_seconds.last().map_or(0, |s| s + 1);
    println!(
        "QA settled at second {settled} · seconds with losses: {} · lost since second 5: {total_lost_after_5} · {}",
        lossy_seconds.len(),
        line(&viewer.summary())
    );
    viewer.close();
    host.close();
    drop(proxy);
}
