use std::sync::Arc;

use crate::apps::{AppBackend, AppFilter, AppMixSource};
use crate::pipewire;
use crate::{AudioError, AudioFormat, AudioSink, AudioSource, DeviceInfo, GameCapture};

pub(super) fn game_source(spec: &GameCapture) -> Result<Box<dyn AudioSource>, AudioError> {
    match spec {
        GameCapture::Process(pid) => Err(AudioError::Unsupported(format!(
            "per-process loopback (--audio process {pid}) is a Windows feature; on Linux use \
             --audio app NAME"
        ))),
        GameCapture::App(name) => Ok(Box::new(pipewire::MonitorSource::app(name))),
        _ => Ok(Box::new(AppMixSource::new(
            app_backend()?,
            AppFilter::AllExcept(Vec::new()),
        ))),
    }
}

pub(super) fn app_backend() -> Result<Arc<dyn AppBackend>, AudioError> {
    Ok(Arc::new(pipewire::AppStreams))
}

pub(super) fn mic_source(device: Option<&str>) -> Result<Box<dyn AudioSource>, AudioError> {
    Ok(Box::new(pipewire::MicSource::new(
        device.map(str::to_owned),
    )))
}

pub(super) fn playback_sink(
    device: Option<&str>,
    format: AudioFormat,
) -> Result<Box<dyn AudioSink>, AudioError> {
    Ok(Box::new(pipewire::PlaybackSink::new(
        device.map(str::to_owned),
        format,
    )))
}

pub(super) fn list_devices() -> Result<Vec<DeviceInfo>, AudioError> {
    pipewire::list_devices()
}

pub(super) fn status() -> Vec<String> {
    vec!["backend: native PipeWire (node of each application, microphone and playback)".to_owned()]
}
