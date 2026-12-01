use std::sync::Arc;

use crate::apps::AppBackend;
use crate::wasapi;
use crate::{AudioError, AudioFormat, AudioSink, AudioSource, DeviceInfo, GameCapture};

pub(super) fn game_source(spec: &GameCapture) -> Result<Box<dyn AudioSource>, AudioError> {
    match spec {
        GameCapture::Process(pid) => Ok(Box::new(wasapi::ProcessLoopbackSource::new(*pid))),
        GameCapture::App(name) => Err(AudioError::Unsupported(format!(
            "on Windows the audio of an application is chosen by process: --audio process PID \
             (not \"{name}\")"
        ))),
        _ => Ok(Box::new(wasapi::LoopbackSource::new())),
    }
}

pub(super) fn app_backend() -> Result<Arc<dyn AppBackend>, AudioError> {
    Ok(Arc::new(wasapi::AppSessions))
}

pub(super) fn mic_source(device: Option<&str>) -> Result<Box<dyn AudioSource>, AudioError> {
    Ok(Box::new(wasapi::MicSource::new(device.map(str::to_owned))))
}

pub(super) fn playback_sink(
    device: Option<&str>,
    format: AudioFormat,
) -> Result<Box<dyn AudioSink>, AudioError> {
    Ok(Box::new(wasapi::PlaybackSink::new(
        device.map(str::to_owned),
        format,
    )))
}

pub(super) fn list_devices() -> Result<Vec<DeviceInfo>, AudioError> {
    wasapi::list_devices()
}

pub(super) fn status() -> Vec<String> {
    vec![
        "backend: WASAPI (output loopback, microphone and playback in event-driven shared mode)"
            .to_owned(),
        wasapi::process_loopback_status(),
    ]
}
