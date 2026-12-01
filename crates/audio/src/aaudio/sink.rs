use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::playing::add;
use super::stream::device_id;
use super::{PlaybackSink, Playing, REOPEN_BACKOFF};
use crate::platform::ring::Pull;
use crate::{AudioConfig, AudioError, AudioFormat, AudioSink, DeviceCounters, Played, Render};

impl PlaybackSink {
    pub fn new(device: Option<String>, format: AudioFormat) -> Self {
        Self {
            device,
            format,
            pull: None,
            playing: None,
            past: DeviceCounters::default(),
            last_reopen: None,
        }
    }

    fn start_with(&mut self, config: &AudioConfig, pull: Option<Render>) -> Result<(), AudioError> {
        self.stop();
        self.format = config.format;
        self.past = DeviceCounters::default();
        self.last_reopen = None;
        let device = config.device.clone().or_else(|| self.device.clone());
        let id = device_id(device.as_deref())?;
        self.pull = pull.map(|render| Arc::new(Mutex::new(Pull::new(render))));
        self.open(id)
    }

    fn recover(&mut self) -> Result<(), AudioError> {
        let Some(old) = self.playing.take() else {
            return Err(AudioError::Stopped);
        };
        let reason = old.reason();
        self.past = add(self.past, old.counters());
        drop(old);
        if self
            .last_reopen
            .is_some_and(|at| at.elapsed() < REOPEN_BACKOFF)
        {
            return Err(reason);
        }
        self.last_reopen = Some(Instant::now());
        match self.open(None) {
            Ok(()) => {
                tracing::info!(reason = %reason, "AAudio output reopened on the default device");
                Ok(())
            }
            Err(err) => {
                tracing::warn!(reason = %reason, error = %err, "the AAudio output could not be reopened");
                Err(err)
            }
        }
    }

    fn with_stream<T>(
        &mut self,
        op: impl Fn(&Playing, AudioFormat) -> Result<T, AudioError>,
    ) -> Result<T, AudioError> {
        for _ in 0..2 {
            let playing = self.playing.as_ref().ok_or(AudioError::Stopped)?;
            if !playing.lost() {
                match op(playing, self.format) {
                    Ok(value) => return Ok(value),
                    Err(err) if !playing.lost() => return Err(err),
                    Err(_) => {}
                }
            }
            self.recover()?;
        }
        Err(AudioError::DeviceLost)
    }
}

impl AudioSink for PlaybackSink {
    fn format(&self) -> AudioFormat {
        self.format
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        self.start_with(config, None)
    }

    fn supports_pull(&self) -> bool {
        true
    }

    fn start_pull(&mut self, config: &AudioConfig, render: Render) -> Result<(), AudioError> {
        self.start_with(config, Some(render))
    }

    fn check(&mut self) -> Result<(), AudioError> {
        let playing = self.playing.as_mut().ok_or(AudioError::Stopped)?;
        playing.log_buffer();
        if playing.lost() {
            return self.recover();
        }
        match playing.shared.failure() {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }

    fn device_counters(&self) -> DeviceCounters {
        let current = self
            .playing
            .as_ref()
            .map(Playing::counters)
            .unwrap_or_default();
        add(self.past, current)
    }

    fn wait_ready(&mut self) -> Result<(), AudioError> {
        self.with_stream(|playing, format| playing.shared.wait_ready(format))
    }

    fn write(&mut self, samples: &[i16]) -> Result<Played, AudioError> {
        self.with_stream(|playing, format| {
            playing
                .shared
                .write_frame(format, samples, crate::DEVICE_LATENCY)
        })
    }

    fn stop(&mut self) {
        self.playing = None;
        self.pull = None;
    }

    fn describe(&self) -> String {
        match &self.device {
            Some(device) => format!("output {device} (AAudio)"),
            None => "default output (AAudio)".to_owned(),
        }
    }
}
