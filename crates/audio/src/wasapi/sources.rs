use std::sync::Arc;

use super::endpoint::Endpoint;
use super::running::Running;
use crate::platform::ring::Shared;
use crate::{AudioConfig, AudioError, AudioFormat, AudioSource, Captured};

struct Capture {
    endpoint: Endpoint,
    format: AudioFormat,
    shared: Option<Arc<Shared>>,
    running: Option<Running>,
}

impl Capture {
    fn new(endpoint: Endpoint, format: AudioFormat) -> Self {
        Self {
            endpoint,
            format,
            shared: None,
            running: None,
        }
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        self.stop();
        self.format = config.format;
        if let (Endpoint::Capture(name), Some(device)) = (&mut self.endpoint, &config.device) {
            *name = Some(device.clone());
        }
        let shared = Shared::new(self.format);
        self.running = Some(Running::start(
            self.endpoint.clone(),
            self.format,
            &shared,
            None,
        )?);
        self.shared = Some(shared);
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        let shared = self.shared.as_ref().ok_or(AudioError::Stopped)?;
        shared.read_frame(self.format, out)
    }

    fn stop(&mut self) {
        if let Some(mut running) = self.running.take() {
            running.halt();
        }
        self.shared = None;
    }
}

macro_rules! capture_source {
    ($name:ident) => {
        pub struct $name(Capture);

        impl AudioSource for $name {
            fn format(&self) -> AudioFormat {
                self.0.format
            }

            fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
                self.0.start(config)
            }

            fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
                self.0.read(out)
            }

            fn stop(&mut self) {
                self.0.stop();
            }

            fn describe(&self) -> String {
                match &self.0.endpoint {
                    Endpoint::AllButSelf => "everything playing except coroom (WASAPI)".to_owned(),
                    Endpoint::ProcessTree(pid) => {
                        format!("loopback of process {pid} and its children (WASAPI)")
                    }
                    Endpoint::Capture(Some(name)) => format!("microphone \"{name}\" (WASAPI)"),
                    Endpoint::Capture(None) => "default microphone (WASAPI)".to_owned(),
                    Endpoint::Render(_) => "output (WASAPI)".to_owned(),
                }
            }
        }
    };
}

capture_source!(LoopbackSource);
capture_source!(ProcessLoopbackSource);
capture_source!(MicSource);

impl LoopbackSource {
    pub fn new() -> Self {
        Self(Capture::new(Endpoint::AllButSelf, AudioFormat::GAME))
    }
}

impl Default for LoopbackSource {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessLoopbackSource {
    pub fn new(pid: u32) -> Self {
        Self(Capture::new(Endpoint::ProcessTree(pid), AudioFormat::GAME))
    }
}

impl MicSource {
    pub fn new(device: Option<String>) -> Self {
        Self(Capture::new(Endpoint::Capture(device), AudioFormat::VOICE))
    }
}
