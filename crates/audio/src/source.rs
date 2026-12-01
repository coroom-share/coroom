use crate::{AudioConfig, AudioError, AudioFormat, Captured, PlatformProcessing, apps};

pub trait AudioSource: Send {
    fn format(&self) -> AudioFormat;

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError>;

    fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError>;

    fn stop(&mut self);

    fn describe(&self) -> String {
        "audio source".to_owned()
    }

    fn set_app_filter(&mut self, _filter: &apps::AppFilter) -> bool {
        false
    }

    fn platform_processing(&self) -> PlatformProcessing {
        PlatformProcessing::NONE
    }

    fn read_frame(&mut self, buffer: &mut [f32]) -> Result<usize, AudioError> {
        let needed = self.format().samples_per_frame();
        if buffer.len() < needed {
            return Err(AudioError::BufferTooSmall {
                needed,
                available: buffer.len(),
            });
        }
        let mut pcm = Vec::with_capacity(needed);
        let captured = self.read(&mut pcm)?;
        for (out, sample) in buffer.iter_mut().zip(&pcm[..captured.samples]) {
            *out = f32::from(*sample) / 32_768.0;
        }
        Ok(captured.samples)
    }
}
