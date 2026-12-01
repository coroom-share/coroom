use crate::{AudioConfig, AudioError, AudioFormat, DeviceCounters, Played, Render};

pub trait AudioSink: Send {
    fn format(&self) -> AudioFormat;

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError>;

    fn wait_ready(&mut self) -> Result<(), AudioError> {
        Ok(())
    }

    fn write(&mut self, samples: &[i16]) -> Result<Played, AudioError>;

    fn supports_pull(&self) -> bool {
        false
    }

    fn start_pull(&mut self, config: &AudioConfig, render: Render) -> Result<(), AudioError> {
        let _ = (config, render);
        Err(AudioError::Unsupported(
            "this output does not play on demand".to_owned(),
        ))
    }

    fn check(&mut self) -> Result<(), AudioError> {
        Ok(())
    }

    fn device_counters(&self) -> DeviceCounters {
        DeviceCounters::default()
    }

    fn stop(&mut self);

    fn describe(&self) -> String {
        "audio output".to_owned()
    }
}
