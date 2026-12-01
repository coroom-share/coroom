use std::sync::Arc;

use super::apps::resolve_app;
use super::run::spawn;
use super::stream::{Kind, Running};
use crate::platform::ring::Shared;
use crate::{AudioConfig, AudioError, AudioFormat, AudioSource, Captured};

pub struct MonitorSource {
    app: Option<String>,
    format: AudioFormat,
    shared: Option<Arc<Shared>>,
    running: Option<Running>,
    target: Option<String>,
}

impl MonitorSource {
    pub fn system() -> Self {
        Self {
            app: None,
            format: AudioFormat::GAME,
            shared: None,
            running: None,
            target: None,
        }
    }

    pub fn app(name: &str) -> Self {
        Self {
            app: Some(name.to_owned()),
            ..Self::system()
        }
    }
}

impl AudioSource for MonitorSource {
    fn format(&self) -> AudioFormat {
        self.format
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        self.stop();
        self.format = config.format;
        let target = match &self.app {
            Some(app) => Some(resolve_app(app)?),
            None => None,
        };
        let shared = Shared::new(self.format);
        let kind = Kind::Capture {
            capture_sink: self.app.is_none(),
            role: "Game",
        };
        self.running = Some(spawn(kind, self.format, target.clone(), &shared, None)?);
        self.shared = Some(shared);
        self.target = target;
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        let shared = self.shared.as_ref().ok_or(AudioError::Stopped)?;
        shared.read_frame(self.format, out)
    }

    fn stop(&mut self) {
        if let Some(mut running) = self.running.take() {
            running.stop();
        }
        self.shared = None;
    }

    fn describe(&self) -> String {
        match &self.app {
            Some(app) => format!("application \"{app}\" (PipeWire)"),
            None => "default output monitor (PipeWire)".to_owned(),
        }
    }
}

pub struct MicSource {
    device: Option<String>,
    format: AudioFormat,
    shared: Option<Arc<Shared>>,
    running: Option<Running>,
}

impl MicSource {
    pub fn new(device: Option<String>) -> Self {
        Self {
            device,
            format: AudioFormat::VOICE,
            shared: None,
            running: None,
        }
    }
}

impl AudioSource for MicSource {
    fn format(&self) -> AudioFormat {
        self.format
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        self.stop();
        self.format = config.format;
        let device = config.device.clone().or_else(|| self.device.clone());
        let shared = Shared::new(self.format);
        let kind = Kind::Capture {
            capture_sink: false,
            role: "Communication",
        };
        self.running = Some(spawn(kind, self.format, device, &shared, None)?);
        self.shared = Some(shared);
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        let shared = self.shared.as_ref().ok_or(AudioError::Stopped)?;
        shared.read_frame(self.format, out)
    }

    fn stop(&mut self) {
        if let Some(mut running) = self.running.take() {
            running.stop();
        }
        self.shared = None;
    }

    fn describe(&self) -> String {
        match &self.device {
            Some(device) => format!("microphone \"{device}\" (PipeWire)"),
            None => "default microphone (PipeWire)".to_owned(),
        }
    }
}
