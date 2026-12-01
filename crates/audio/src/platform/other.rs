use std::sync::Arc;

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

pub(super) fn mic_source(_device: Option<&str>) -> Result<Box<dyn AudioSource>, AudioError> {
    Err(AudioError::Unsupported(
        "this binary has no microphone capture".to_owned(),
    ))
}

pub(super) fn playback_sink(
    _device: Option<&str>,
    _format: AudioFormat,
) -> Result<Box<dyn AudioSink>, AudioError> {
    Err(AudioError::Unsupported(
        "this binary has no audio playback".to_owned(),
    ))
}

pub(super) fn list_devices() -> Result<Vec<DeviceInfo>, AudioError> {
    Err(AudioError::Unsupported(
        "this binary has no audio backend".to_owned(),
    ))
}

pub(super) fn status() -> Vec<String> {
    Vec::new()
}
