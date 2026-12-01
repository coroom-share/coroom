use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_session::Session;
use coroom_session::audio::AudioSource;
use coroom_session::audio::synthetic::ToneSource;
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::LatencyLedger;
use coroom_session::loopback::{LoopbackConfig, NullSink};
use coroom_session::remote::{GuestAudio, HostAudio, RemoteSession};

use crate::FPS;
use crate::common::{Account, TestServer};
use crate::sink::DiscardSink;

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

fn guest(account: Account, code: &str) -> RemoteSession {
    let mut session = RemoteSession::guest(
        account.identity,
        account.config,
        code,
        DecoderSet::openh264(),
        Box::new(NullSink),
        None,
        Arc::new(LatencyLedger::new()),
    )
    .with_guest_audio(GuestAudio {
        speaker: Some(Box::new(DiscardSink::new())),
        voice: None,
        mute_game: false,
        frame_ms: 10,
    });
    session.start().expect("guest start");
    session
}

pub fn start(server: &TestServer) -> (RemoteSession, [RemoteSession; 2]) {
    let host = host(server.config());
    let mut code = None;
    let deadline = Instant::now() + Duration::from_secs(15);
    while code.is_none() && Instant::now() < deadline {
        code = host.room_code();
        std::thread::sleep(Duration::from_millis(50));
    }
    let code = code.expect("room code");
    let guests = [guest(server.config(), &code), guest(server.config(), &code)];
    let deadline = Instant::now() + Duration::from_secs(30);
    while guests
        .iter()
        .any(|guest| guest.summary().frames_presented == 0)
    {
        assert!(Instant::now() < deadline, "the guests are not presenting");
        std::thread::sleep(Duration::from_millis(100));
    }
    (host, guests)
}
