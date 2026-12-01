#[path = "../common/mod.rs"]
mod common;

use coroom_testkit::timing_assert;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use common::{Account, NoisyCapturer, TestServer};
use coroom_session::Session;
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::capture::{CaptureError, CaptureTarget, CapturedFrame, Capturer};
use coroom_session::codec::{Backend, Codec, DecoderBackend, DecoderSet, EncoderSet};
use coroom_session::latency::{LatencyLedger, LatencySummary, Stage};
use coroom_session::loopback::{DecodedFrame, FrameSink, LoopbackConfig, NullSink, SinkError};
use coroom_session::remote::{QualityLevel, RemoteSession, SessionEvent};
use coroom_session::{GuestId, SessionError, SessionState};
use coroom_transport::Path;
use coroom_transport::crypto::MediaError;
use coroom_transport::lossy::{LossyConfig, UdpLossy};
use coroom_transport::proto::media::Track;

mod delivery;
use delivery::*;

mod freezes;

mod encryption;

mod codecs;
use codecs::*;

mod cursor;

mod accounts;

mod reconnect;

mod still_screen;

mod resolution;

mod source_change;

mod outages;

mod sharing;
use sharing::*;

mod handover;

mod game_audio;

mod policed;

mod video_off;
use video_off::*;

mod video_off_room;
use video_off_room::*;

mod video_back;

const FPS: u32 = 30;
const FRAMES: u64 = 150;
const SESSION_LIMIT: Duration = Duration::from_secs(60);

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn video(frames: Option<u64>) -> LoopbackConfig {
    LoopbackConfig {
        width: 640,
        height: 360,
        fps: FPS,
        bitrate_kbps: 1_500,
        frames,
        yuv444: false,
        hdr: false,
    }
}

fn host(account: Account) -> RemoteSession {
    host_with(account, EncoderSet::openh264())
}

fn host_with(account: Account, encoders: EncoderSet) -> RemoteSession {
    let mut session = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(SyntheticCapturer::new(640, 360, FPS)),
        encoders,
        video(None),
        Arc::new(LatencyLedger::new()),
    );
    session.start().expect("host start");
    session
}

fn guest(account: Account, code: &str, frames: Option<u64>) -> RemoteSession {
    guest_with(
        account,
        code,
        frames,
        DecoderSet::openh264(),
        Box::new(NullSink),
    )
}

fn guest_with(
    account: Account,
    code: &str,
    frames: Option<u64>,
    decoders: DecoderSet,
    sink: Box<dyn FrameSink>,
) -> RemoteSession {
    let mut session = RemoteSession::guest(
        account.identity,
        account.config,
        code,
        decoders,
        sink,
        frames,
        Arc::new(LatencyLedger::new()),
    );
    session.start().expect("guest start");
    session
}

fn wait_until(what: &str, limit: Duration, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + limit;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn room_code(host: &RemoteSession) -> String {
    let mut code = None;
    wait_until("the room", Duration::from_secs(10), || {
        assert!(
            !host.is_finished(),
            "the host ended: {:?}",
            host.end_reason()
        );
        code = host.room_code();
        code.is_some()
    });
    code.expect("code")
}

fn finish(
    mut guest: RemoteSession,
    mut host: RemoteSession,
) -> (LatencySummary, RemoteSession, RemoteSession) {
    let finished = guest.wait(SESSION_LIMIT);
    assert!(
        finished,
        "the guest did not finish in time:\n{}",
        guest.summary()
    );
    assert_eq!(guest.end_reason(), None, "{}", guest.summary());
    let summary = guest.summary();
    guest.close();
    host.close();
    (summary, guest, host)
}

fn delivered(summary: &LatencySummary) -> f64 {
    let presented = summary.frames_presented as f64;
    presented / (presented + summary.drops_total as f64)
}
