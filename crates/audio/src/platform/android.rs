use std::sync::Arc;

use crate::aaudio;
use crate::apps::AppBackend;
use crate::{AudioError, AudioFormat, AudioSink, AudioSource, DeviceInfo, GameCapture};

pub(super) fn game_source(spec: &GameCapture) -> Result<Box<dyn AudioSource>, AudioError> {
    Err(AudioError::Unsupported(format!(
        "this binary has no system audio capture ({spec})"
    )))
}

pub(super) fn app_backend() -> Result<Arc<dyn AppBackend>, AudioError> {
    Err(AudioError::Unsupported(
        "this binary has no per-application audio".to_owned(),
    ))
}

pub(super) fn mic_source(device: Option<&str>) -> Result<Box<dyn AudioSource>, AudioError> {
    Ok(Box::new(aaudio::MicSource::new(device.map(str::to_owned))))
}

pub(super) fn playback_sink(
    device: Option<&str>,
    format: AudioFormat,
) -> Result<Box<dyn AudioSink>, AudioError> {
    Ok(Box::new(aaudio::PlaybackSink::new(
        device.map(str::to_owned),
        format,
    )))
}

pub(super) fn list_devices() -> Result<Vec<DeviceInfo>, AudioError> {
    Err(AudioError::Unsupported(
        "AAudio does not enumerate devices: on Android the app gives the list \
         (AudioManager.getDevices) and devices are chosen by id"
            .to_owned(),
    ))
}

pub(super) fn status() -> Vec<String> {
    vec![
        "backend: AAudio (low-latency on-demand output; microphone with the \
         VOICE_COMMUNICATION preset)"
            .to_owned(),
    ]
}
