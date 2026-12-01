use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use coroom_audio::processing::{ProcessingOptions, VoiceProcessor};
use coroom_audio::synthetic::ToneSource;
use coroom_audio::{AudioConfig, AudioError, AudioFormat, AudioSource};
use coroom_transport::proto::media::Track;

use super::super::super::{Core, SessionEvent};
use super::super::{AudioIssue, AudioOut, VoiceInput, voice_capture_loop};
use crate::latency::LatencyLedger;

pub(super) struct FlakyMic {
    tone: ToneSource,
    fail_start: bool,
    frames: u32,
    read: Arc<AtomicU32>,
}

impl FlakyMic {
    pub(super) fn new(fail_start: bool, frames: u32) -> Self {
        Self {
            tone: ToneSource::new(440.0, 1),
            fail_start,
            frames,
            read: Arc::new(AtomicU32::new(0)),
        }
    }
}

impl AudioSource for FlakyMic {
    fn format(&self) -> AudioFormat {
        self.tone.format()
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        if self.fail_start {
            return Err(AudioError::NoSuchDevice("Example microphone".into()));
        }
        self.tone.start(config)
    }

    fn read(&mut self, out: &mut Vec<i16>) -> Result<coroom_audio::Captured, AudioError> {
        if self.read.fetch_add(1, Ordering::AcqRel) >= self.frames {
            return Err(AudioError::DeviceLost);
        }
        self.tone.read(out)
    }

    fn stop(&mut self) {
        self.tone.stop();
    }
}

#[derive(Default)]
pub(super) struct CountingOut {
    pub(super) sent: AtomicU32,
}

impl AudioOut for CountingOut {
    fn send(&self, _track: Track, _seq: u32, _sealed: &[u8]) -> bool {
        self.sent.fetch_add(1, Ordering::AcqRel);
        true
    }

    fn has_targets(&self, _track: Track) -> bool {
        true
    }

    fn host_us(&self, _at: Instant) -> Option<u64> {
        Some(0)
    }

    fn speaking(&self, _speaking: bool) {}
}

pub(super) fn test_core() -> Arc<Core> {
    Arc::new(Core::new(
        crate::Role::Host,
        coroom_transport::crypto::Identity::generate().expect("identity"),
        Arc::new(LatencyLedger::default()),
        false,
    ))
}

pub(super) fn issues(core: &Core) -> Vec<AudioIssue> {
    core.events_rx
        .try_iter()
        .filter_map(|event| match event {
            SessionEvent::Audio(issue) => Some(issue),
            _ => None,
        })
        .collect()
}

pub(super) fn wait_for(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub(super) fn spawn_voice(
    core: &Arc<Core>,
    mic: Box<dyn AudioSource>,
) -> (Arc<CountingOut>, std::thread::JoinHandle<()>) {
    let control = core.audio.clone();
    control.set_voice_enabled(true);
    control.set_voice_allowed(true);
    control.set_push_to_talk(true);
    control.set_talk_pressed(true);
    let out = Arc::new(CountingOut::default());
    let (thread_core, thread_out) = (Arc::clone(core), Arc::clone(&out));
    let processor = VoiceProcessor::new(ProcessingOptions::NONE).expect("processing");
    let handle = std::thread::spawn(move || {
        let input = VoiceInput::new(mic);
        voice_capture_loop(
            &thread_core,
            input,
            processor,
            10,
            &thread_core.audio,
            thread_out.as_ref(),
        );
    });
    (out, handle)
}
