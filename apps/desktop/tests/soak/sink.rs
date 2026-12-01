use std::sync::{Arc, Mutex, PoisonError};

use coroom_session::audio::synthetic::{CaptureSink, Recording};
use coroom_session::audio::{AudioConfig, AudioError, AudioFormat, AudioSink, Played};

pub struct DiscardSink {
    inner: CaptureSink,
    recording: Arc<Mutex<Recording>>,
}

impl DiscardSink {
    pub fn new() -> Self {
        let inner = CaptureSink::new(2);
        let recording = inner.recording();
        Self { inner, recording }
    }
}

impl AudioSink for DiscardSink {
    fn format(&self) -> AudioFormat {
        self.inner.format()
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        self.inner.start(config)
    }

    fn wait_ready(&mut self) -> Result<(), AudioError> {
        self.inner.wait_ready()
    }

    fn write(&mut self, samples: &[i16]) -> Result<Played, AudioError> {
        let played = self.inner.write(samples)?;
        let mut recording = self
            .recording
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        recording.samples.clear();
        recording.writes.clear();
        Ok(played)
    }

    fn stop(&mut self) {
        self.inner.stop();
    }
}
