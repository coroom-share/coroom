use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_session::Session;
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::{LatencyLedger, SpanStats, Stage};
use coroom_session::loopback::{LoopbackConfig, NullSink};
use coroom_session::remote::{RemoteSession, SessionEvent};

use crate::common::{Account, NoisyCapturer, TestServer};
use crate::{CAPTURE, MAX_KBPS, Profile, SESSION_LIMIT};

pub struct Measured {
    pub pacing: SpanStats,
    pub probe_kbps: u32,
    pub bitrate_kbps: f64,
    pub presented: u64,
}

fn host(account: Account, profile: &Profile) -> RemoteSession {
    let mut session = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(NoisyCapturer::new(SyntheticCapturer::new(
            CAPTURE.0,
            CAPTURE.1,
            profile.fps,
        ))),
        EncoderSet::openh264(),
        LoopbackConfig {
            width: CAPTURE.0,
            height: CAPTURE.1,
            fps: profile.fps,
            bitrate_kbps: MAX_KBPS,
            frames: None,
            yuv444: false,
            hdr: false,
        },
        Arc::new(LatencyLedger::new()),
    );
    session.start().expect("host start");
    session
}

fn guest(account: Account, code: &str, frames: u64) -> RemoteSession {
    let mut session = RemoteSession::guest(
        account.identity,
        account.config,
        code,
        DecoderSet::openh264(),
        Box::new(NullSink),
        Some(frames),
        Arc::new(LatencyLedger::new()),
    );
    session.start().expect("guest start");
    session
}

fn room_code(host: &RemoteSession) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(
            !host.is_finished(),
            "the host finished: {:?}",
            host.end_reason()
        );
        if let Some(code) = host.room_code() {
            return code;
        }
        assert!(deadline > Instant::now(), "no room code");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn run(server: &TestServer, profile: &Profile, seconds: u64) -> Measured {
    let mut host = host(server.config(), profile);
    let events = host.events();
    let code = room_code(&host);
    let frames = u64::from(profile.fps) * seconds;
    let mut guest = guest(server.config(), &code, frames);
    assert!(
        guest.wait(SESSION_LIMIT),
        "{}: the guest did not finish\n{}",
        profile.name,
        guest.summary()
    );
    assert_eq!(
        guest.end_reason(),
        None,
        "{}\n{}",
        profile.name,
        guest.summary()
    );
    let guest_summary = guest.summary();
    let host_summary = host.summary();
    guest.close();
    host.close();
    let probe_kbps = events
        .try_iter()
        .filter_map(|event| match event {
            SessionEvent::LinkProbe { kbps, .. } => Some(kbps),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let pacing = host_summary
        .spans
        .iter()
        .copied()
        .find(|span| span.from == Stage::Encrypted && span.to == Stage::Sent)
        .expect("encrypted → sent span");
    Measured {
        pacing,
        probe_kbps,
        bitrate_kbps: host_summary.bitrate_kbps,
        presented: guest_summary.frames_presented,
    }
}
