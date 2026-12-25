use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_session::Session;
use coroom_session::audio::AudioSource;
use coroom_session::audio::synthetic::{CaptureSink, ToneSource};
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::{LatencyLedger, LatencySummary, Stage};
use coroom_session::loopback::{DecodedFrame, FrameSink, LoopbackConfig, SinkError};
use coroom_session::remote::{GuestAudio, HostAudio, RemoteSession};
use coroom_transport::lossy::{LossyConfig, UdpLossy};

use crate::FPS;
use crate::common::{Account, TestServer};

struct VsyncSink {
    origin: Instant,
}

impl FrameSink for VsyncSink {
    fn present(&mut self, _frame: DecodedFrame) -> Result<(), SinkError> {
        let refresh = Duration::from_micros(16_667);
        let elapsed = self.origin.elapsed();
        let next = refresh * (elapsed.as_micros() / refresh.as_micros() + 1) as u32;
        std::thread::sleep(next.saturating_sub(elapsed));
        Ok(())
    }
}

fn host(account: Account) -> RemoteSession {
    let audio = HostAudio {
        game: Some(Box::new(ToneSource::new(440.0, 2)) as Box<dyn AudioSource>),
        game_bitrate: 0,
        frame_ms: 10,
        voice: None,
        speaker: None,
    };
    let mut session = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(SyntheticCapturer::new(640, 360, FPS)),
        EncoderSet::openh264(),
        LoopbackConfig {
            width: 640,
            height: 360,
            fps: FPS,
            bitrate_kbps: 1_500,
            frames: None,
            yuv444: false,
            hdr: false,
        },
        Arc::new(LatencyLedger::new()),
    )
    .with_host_audio(audio);
    session.start().expect("host start");
    session
}

fn guest(account: Account, code: &str, frames: u64) -> RemoteSession {
    let mut session = RemoteSession::guest(
        account.identity,
        account.config,
        code,
        DecoderSet::openh264(),
        Box::new(VsyncSink {
            origin: Instant::now(),
        }),
        Some(frames),
        Arc::new(LatencyLedger::new()),
    )
    .with_guest_audio(GuestAudio {
        speaker: Some(Box::new(CaptureSink::new(2))),
        voice: None,
        mute_game: false,
        frame_ms: 10,
    });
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
        assert!(Instant::now() < deadline, "timed out waiting for: the room");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn presentation(ledger: &LatencyLedger) -> (f64, Duration) {
    let mut presented: Vec<Instant> = ledger
        .timelines()
        .iter()
        .filter_map(|timeline| timeline.at(Stage::Presented))
        .collect();
    presented.sort_unstable();
    let gap = presented
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .max()
        .unwrap_or_default();
    let fps = match (presented.first(), presented.last()) {
        (Some(first), Some(last)) if last > first => {
            (presented.len() - 1) as f64 / (*last - *first).as_secs_f64()
        }
        _ => 0.0,
    };
    (fps, gap)
}

pub type During<'a> = &'a dyn Fn(&RemoteSession, &RemoteSession);

pub fn run(
    server: &TestServer,
    profile: &str,
    seconds: u64,
    proxy: Option<LossyConfig>,
    during: During<'_>,
) -> (LatencySummary, f64, Duration, f64) {
    let mut host_config = server.config();
    let mut guest_config = server.config();
    let proxy = proxy.map(|config| {
        let port = UdpSocket::bind("127.0.0.1:0")
            .and_then(|socket| socket.local_addr())
            .expect("free port")
            .port();
        let host_addr: SocketAddr = (Ipv4Addr::LOCALHOST, port).into();
        let proxy = server
            .runtime
            .block_on(UdpLossy::start(host_addr, config))
            .expect("proxy");
        host_config.bind = Some(host_addr);
        host_config.advertise_candidates = Some(vec![proxy.addr()]);
        guest_config.advertise_candidates = Some(Vec::new());
        proxy
    });
    let mut host = host(host_config);
    let code = room_code(&host);
    let mut guest = guest(guest_config, &code, u64::from(FPS) * seconds);
    during(&host, &guest);
    let finished = guest.wait(Duration::from_secs(seconds * 4 + 30));
    assert!(
        finished,
        "{profile}: the guest did not finish\n{}",
        guest.summary()
    );
    assert_eq!(guest.end_reason(), None, "{profile}\n{}", guest.summary());
    let summary = guest.summary();
    let (fps, gap) = presentation(guest.ledger());
    guest.close();
    host.close();
    let link_loss = proxy.as_ref().map_or(f64::NAN, |proxy| {
        let stats = proxy.stats();
        let total = stats.forwarded() + stats.dropped();
        100.0 * stats.dropped() as f64 / total.max(1) as f64
    });
    (summary, fps, gap, link_loss)
}
