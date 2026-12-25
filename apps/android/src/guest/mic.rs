use std::time::Duration;

use coroom_session::audio::{
    AudioConfig, AudioError, AudioSource, Captured, PlatformProcessing, mic_source,
};

use super::*;

const SILENCE_EVERY: Duration = Duration::from_millis(100);

pub(super) struct ClosedMic(pub(super) Box<dyn AudioSource>);

impl AudioSource for ClosedMic {
    fn format(&self) -> AudioFormat {
        self.0.format()
    }

    fn start(&mut self, _config: &AudioConfig) -> Result<(), AudioError> {
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        thread::sleep(SILENCE_EVERY);
        let format = self.format();
        out.clear();
        out.resize(format.samples_per_frame(), 0);
        Ok(Captured {
            samples: out.len(),
            captured_at: Instant::now(),
            channels: format.channels,
        })
    }

    fn stop(&mut self) {}

    fn describe(&self) -> String {
        "microphone not opened yet".to_owned()
    }

    fn platform_processing(&self) -> PlatformProcessing {
        self.0.platform_processing()
    }
}

fn not_opened(error: impl std::fmt::Display) -> Failure {
    Failure::new(
        Sentence::new("audio_microphone_not_opened"),
        error.to_string(),
    )
}

impl Guest {
    pub fn set_mic_muted(&self, muted: bool) -> Result<(), Failure> {
        let mut open = lock(&self.mic_open);
        if !muted && !*open {
            let mic = mic_source(None).map_err(not_opened)?;
            self.audio.replace_mic(mic).map_err(not_opened)?;
            *open = true;
        }
        self.audio.set_mic_muted(muted);
        Ok(())
    }
}
