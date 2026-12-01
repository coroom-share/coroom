#![allow(missing_docs)]

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{NoisyCapturer, TestServer};
use coroom_session::Session;
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::{LatencyLedger, Stage};
use coroom_session::loopback::{LoopbackConfig, NullSink};
use coroom_session::remote::RemoteSession;
use coroom_testkit::timing_assert;
use coroom_transport::lossy::{LossyConfig, UdpLossy};

const FPS: u32 = 60;
const PERIOD: Duration = Duration::from_millis(300);
const OUTAGE: Duration = Duration::from_millis(100);
const CUTS: u32 = 20;
const STALL: Duration = Duration::from_millis(50);
const RECOVERY: Duration = Duration::from_millis(200);

fn wait_until(what: &str, limit: Duration, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + limit;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn stalls(ledger: &LatencyLedger, after: Instant) -> Vec<(Duration, Duration)> {
    let mut presented: Vec<Instant> = ledger
        .timelines()
        .iter()
        .filter_map(|timeline| timeline.at(Stage::Presented))
        .filter(|at| *at > after)
        .collect();
    presented.sort();
    presented
        .windows(2)
        .filter(|pair| pair[1] - pair[0] > STALL)
        .map(|pair| (pair[0] - after, pair[1] - pair[0]))
        .collect()
}

#[test]
fn video_recovers_quickly_after_each_lost_group() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
    let limit = Duration::from_secs(30).mul_f64(common::load_factor());
    let server = TestServer::start();
    let port = std::net::UdpSocket::bind("127.0.0.1:0")
        .and_then(|socket| socket.local_addr())
        .expect("free port")
        .port();
    let host_addr: SocketAddr = (std::net::Ipv4Addr::LOCALHOST, port).into();
    let proxy = server
        .runtime
        .block_on(UdpLossy::start(
            host_addr,
            LossyConfig {
                loss: 0.05,
                delay: Duration::from_micros(2_500),
                jitter: Duration::from_micros(500),
                ..LossyConfig::contract()
            },
        ))
        .expect("proxy");
    let mut host_account = server.config();
    host_account.bind = Some(host_addr);
    host_account.advertise_candidates = Some(vec![proxy.addr()]);
    let mut host = RemoteSession::host(
        host_account.identity,
        host_account.config,
        Box::new(NoisyCapturer::new(SyntheticCapturer::new(1280, 720, FPS))),
        EncoderSet::openh264(),
        LoopbackConfig {
            width: 1280,
            height: 720,
            fps: FPS,
            bitrate_kbps: 8_000,
            frames: None,
            yuv444: false,
            hdr: false,
        },
        Arc::new(LatencyLedger::new()),
    );
    host.start().expect("host start");
    let mut code = None;
    wait_until("the room", limit, || {
        code = host.room_code();
        code.is_some()
    });
    let mut guest_account = server.config();
    guest_account.advertise_candidates = Some(Vec::new());
    let mut guest = RemoteSession::guest(
        guest_account.identity,
        guest_account.config,
        code.expect("room code").as_str(),
        DecoderSet::openh264(),
        Box::new(NullSink),
        None,
        Arc::new(LatencyLedger::new()),
    );
    guest.start().expect("guest start");
    let ledger = Arc::clone(guest.ledger());
    wait_until("the first second of video", limit, || {
        guest.summary().frames_presented >= u64::from(FPS)
    });
    let measuring = Instant::now();
    for _ in 0..CUTS {
        std::thread::sleep(PERIOD - OUTAGE);
        proxy.set_cut(true);
        std::thread::sleep(OUTAGE);
        proxy.set_cut(false);
    }
    let after_cuts = guest.summary().frames_presented;
    wait_until("video after the last cut", limit, || {
        guest.summary().frames_presented > after_cuts
    });
    std::thread::sleep(PERIOD);
    assert_eq!(guest.end_reason(), None, "{}", guest.summary());
    let found = stalls(&ledger, measuring);
    let summary = guest.summary();
    for (at, gap) in &found {
        println!("stall of {gap:?} at {at:?}");
    }
    println!(
        "{} stalls over {STALL:?}; proxy {} forwarded, {} dropped\n{summary}",
        found.len(),
        proxy.stats().forwarded(),
        proxy.stats().dropped()
    );
    assert!(
        proxy.stats().forwarded() > u64::from(FPS) * 10,
        "the video went through the proxy"
    );
    timing_assert!(
        summary.frames_presented >= u64::from(FPS) * 4,
        "video kept flowing: {summary}"
    );
    let worst = found.iter().map(|(_, gap)| *gap).max().unwrap_or_default();
    timing_assert!(
        worst <= OUTAGE + RECOVERY,
        "a stall of {worst:?} after a {OUTAGE:?} cut (bound {RECOVERY:?} after it)"
    );
    guest.close();
    host.close();
    drop(server);
}
