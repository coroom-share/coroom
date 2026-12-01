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

const FPS: u32 = 30;
const SPIKE: Duration = Duration::from_millis(1500);
const SPIKE_DELAY: Duration = Duration::from_millis(300);
const RECOVERY: Duration = Duration::from_millis(500);
const WARM_UP_FRAMES: u64 = 10 * FPS as u64;
const LIMIT: Duration = Duration::from_secs(30);

fn wait_until(what: &str, limit: Duration, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + limit;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn presented_after(ledger: &LatencyLedger, after: Instant) -> Option<Instant> {
    ledger
        .timelines()
        .iter()
        .filter(|timeline| timeline.at(Stage::Captured).is_some_and(|at| at > after))
        .filter_map(|timeline| timeline.at(Stage::Presented))
        .min()
}

#[test]
fn video_returns_within_half_a_second_after_a_delay_spike() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
    let limit = LIMIT.mul_f64(common::load_factor());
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
                loss: 0.0,
                delay: Duration::from_millis(3),
                jitter: Duration::ZERO,
                ..LossyConfig::contract()
            },
        ))
        .expect("proxy");
    let video = LoopbackConfig {
        width: 640,
        height: 360,
        fps: FPS,
        bitrate_kbps: 1_500,
        frames: None,
        yuv444: false,
        hdr: false,
    };
    let mut host_account = server.config();
    host_account.bind = Some(host_addr);
    host_account.advertise_candidates = Some(vec![proxy.addr()]);
    let mut host = RemoteSession::host(
        host_account.identity,
        host_account.config,
        Box::new(NoisyCapturer::new(SyntheticCapturer::new(640, 360, FPS))),
        EncoderSet::openh264(),
        video,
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
        code.expect("room code"),
        DecoderSet::openh264(),
        Box::new(NullSink),
        None,
        Arc::new(LatencyLedger::new()),
    );
    guest.start().expect("guest start");
    let ledger = Arc::clone(guest.ledger());
    wait_until("the guest clock to settle", limit, || {
        guest.summary().frames_presented >= WARM_UP_FRAMES
    });

    proxy.set_extra_delay_to_client(SPIKE_DELAY);
    let spike_started = Instant::now();
    wait_until("the end of the spike", SPIKE * 2, || {
        spike_started.elapsed() >= SPIKE
    });
    proxy.set_extra_delay_to_client(Duration::ZERO);
    let spike_ended = Instant::now();

    let mut back = None;
    wait_until("video captured after the spike", limit, || {
        assert_eq!(guest.end_reason(), None, "{}", guest.summary());
        back = presented_after(&ledger, spike_ended);
        back.is_some()
    });
    let recovery = back
        .expect("presented")
        .saturating_duration_since(spike_ended);
    let presented = guest.summary().frames_presented;
    wait_until("video to keep flowing", limit, || {
        guest.summary().frames_presented >= presented + u64::from(FPS)
    });
    println!(
        "video back {recovery:?} after a {SPIKE_DELAY:?} delay spike of {SPIKE:?}\n{}",
        guest.summary()
    );
    timing_assert!(
        recovery <= RECOVERY,
        "video took {recovery:?} to return after the delay spike (bound {RECOVERY:?})"
    );
    guest.close();
    host.close();
    drop(server);
}
