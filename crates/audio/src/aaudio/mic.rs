use std::time::Instant;

use ndk::audio as aa;

use super::recording::Recording;
use super::stream::{Spec, backend, device_id, open_error, open_stream};
use super::{REOPEN_BACKOFF, VOICE_COMMUNICATION};
use crate::{
    AudioConfig, AudioError, AudioFormat, AudioSource, Captured, PlatformProcessing,
    SAMPLES_PER_CHANNEL,
};

pub struct MicSource {
    device: Option<String>,
    format: AudioFormat,
    recording: Option<Recording>,
    platform: Option<PlatformProcessing>,
    last_reopen: Option<Instant>,
}

impl MicSource {
    pub fn new(device: Option<String>) -> Self {
        Self {
            device,
            format: AudioFormat::VOICE,
            recording: None,
            platform: None,
            last_reopen: None,
        }
    }

    pub fn with_platform_processing(mut self, processing: PlatformProcessing) -> Self {
        self.platform = Some(processing);
        self
    }

    fn open(&mut self, device: Option<i32>) -> Result<(), AudioError> {
        let spec = Spec {
            output: false,
            format: self.format,
            device_id: device,
        };
        let (stream, granted) = open_stream(&spec, &[aa::AudioSharingMode::Shared], || None)?;
        let preset = stream.0.input_preset();
        stream
            .0
            .request_start()
            .map_err(|err| open_error(err, false))?;
        tracing::info!(
            sharing = ?granted.sharing,
            performance = ?granted.performance,
            preset = ?preset,
            device_id = granted.device_id,
            burst_frames = granted.burst,
            capacity_frames = granted.capacity,
            device = ?granted.device,
            "AAudio microphone"
        );
        self.recording = Some(Recording {
            stream,
            granted,
            voice_preset: preset == aa::AudioInputPreset::VoiceCommunication,
            bytes: vec![0; SAMPLES_PER_CHANNEL * granted.device.bytes_per_frame()],
            underruns: 0,
            overruns: 0,
        });
        Ok(())
    }

    fn recover(&mut self, reason: aa::AudioError) -> Result<(), AudioError> {
        self.recording = None;
        let lost = AudioError::DeviceLost;
        if self
            .last_reopen
            .is_some_and(|at| at.elapsed() < REOPEN_BACKOFF)
        {
            return Err(lost);
        }
        self.last_reopen = Some(Instant::now());
        match self.open(None) {
            Ok(()) => {
                tracing::info!(reason = ?reason, "AAudio microphone reopened on the default device");
                Ok(())
            }
            Err(err) => {
                tracing::warn!(reason = ?reason, error = %err, "the AAudio microphone could not be reopened");
                Err(err)
            }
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
        self.last_reopen = None;
        let device = config.device.clone().or_else(|| self.device.clone());
        let id = device_id(device.as_deref())?;
        self.open(id)
    }

    fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        for _ in 0..2 {
            let recording = self.recording.as_mut().ok_or(AudioError::Stopped)?;
            match recording.read(self.format, out) {
                Ok(captured) => return Ok(captured),
                Err(aa::AudioError::Disconnected) => self.recover(aa::AudioError::Disconnected)?,
                Err(err) => return Err(backend(format!("microphone read ({err:?})"))),
            }
        }
        Err(AudioError::DeviceLost)
    }

    fn stop(&mut self) {
        if let Some(recording) = self.recording.take()
            && (recording.underruns > 0 || recording.overruns > 0)
        {
            tracing::debug!(
                underruns = recording.underruns,
                overruns = recording.overruns,
                "AAudio microphone closed"
            );
        }
    }

    fn describe(&self) -> String {
        match &self.device {
            Some(device) => format!("microphone {device} (AAudio)"),
            None => "default microphone (AAudio)".to_owned(),
        }
    }

    fn platform_processing(&self) -> PlatformProcessing {
        if let Some(processing) = self.platform {
            return processing;
        }
        match &self.recording {
            Some(recording) if !recording.voice_preset => PlatformProcessing::NONE,
            _ => VOICE_COMMUNICATION,
        }
    }
}
