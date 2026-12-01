use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coroom_session::audio::processing::ProcessingOptions;
use coroom_session::audio::synthetic::{CaptureSink, Recording, ToneSource};
use coroom_session::audio::{AudioSink, AudioSource};
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::LatencyLedger;
use coroom_session::loopback::{DecodedFrame, FrameSink, LoopbackConfig, SinkError};
use coroom_session::remote::{GuestAudio, HostAudio, RemoteSession, VoiceInput};
use coroom_session::{Permissions, Session};

use crate::common::Account;
use crate::support::{FPS, GAME_HZ, wait_until};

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

fn tone_mic(freq: f64) -> VoiceInput {
    VoiceInput {
        processing: ProcessingOptions::NONE,
        ..VoiceInput::new(Box::new(ToneSource::new(freq, 1)))
    }
}

pub type Tape = Arc<Mutex<Recording>>;

pub fn tape(tape: &Tape) -> Recording {
    tape.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

pub fn tail(tape: &Tape, seconds: usize) -> Recording {
    let recording = tape.lock().unwrap_or_else(|p| p.into_inner());
    let keep = seconds * 48_000 * usize::from(recording.channels.max(1));
    let from = recording.samples.len().saturating_sub(keep);
    Recording {
        channels: recording.channels,
        samples: recording.samples[from..].to_vec(),
        writes: Vec::new(),
        underruns: recording.underruns,
    }
}

pub struct Host {
    pub session: RemoteSession,
    pub speaker: Option<Tape>,
}

pub fn host(account: Account, game: bool, voice: Option<f64>, speaker: bool) -> Host {
    let sink = CaptureSink::new(1);
    let tape = speaker.then(|| sink.recording());
    let audio = HostAudio {
        game: game.then(|| Box::new(ToneSource::new(GAME_HZ, 2)) as Box<dyn AudioSource>),
        game_bitrate: 0,
        frame_ms: 10,
        voice: voice.map(tone_mic),
        speaker: speaker.then(|| Box::new(sink) as Box<dyn AudioSink>),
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
    Host {
        session,
        speaker: tape,
    }
}

pub struct Guest {
    pub session: RemoteSession,
    pub speaker: Tape,
}

pub fn guest(account: Account, code: &str, frames: Option<u64>, voice: Option<f64>) -> Guest {
    let sink = CaptureSink::new(2);
    let speaker = sink.recording();
    let mut session = RemoteSession::guest(
        account.identity,
        account.config,
        code,
        DecoderSet::openh264(),
        Box::new(VsyncSink {
            origin: Instant::now(),
        }),
        frames,
        Arc::new(LatencyLedger::new()),
    )
    .with_guest_audio(GuestAudio {
        speaker: Some(Box::new(sink)),
        voice: voice.map(tone_mic),
        mute_game: false,
        frame_ms: 10,
    });
    session.start().expect("guest start");
    Guest { session, speaker }
}

pub fn allow_voice(host: &mut RemoteSession, count: usize, voice: bool) {
    wait_until("the guests", Duration::from_secs(20), || {
        host.guests().iter().filter(|g| g.path.is_some()).count() >= count
    });
    for status in host.guests() {
        assert!(status.permissions.voice, "joins with voice allowed");
        let permissions = Permissions {
            voice,
            ..status.permissions
        };
        host.set_permissions(status.guest, permissions)
            .expect("permissions");
    }
}
