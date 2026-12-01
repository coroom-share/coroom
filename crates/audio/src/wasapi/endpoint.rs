use wasapi::{
    AudioCaptureClient, AudioRenderClient, DeviceEnumerator, Direction, SampleType, WaveFormat,
};

use crate::pacing::Pacing;
use crate::{AudioError, AudioFormat, SAMPLE_RATE_HZ};

pub(super) fn backend(err: impl std::fmt::Display) -> AudioError {
    AudioError::Backend(format!("WASAPI: {err}"))
}

#[derive(Debug, Clone)]
pub(super) enum Endpoint {
    ProcessTree(u32),
    AllButSelf,
    Capture(Option<String>),
    Render(Option<String>),
}

pub(super) enum Io {
    Capture(AudioCaptureClient),
    Render(AudioRenderClient, Pacing),
}

pub(super) fn device(
    enumerator: &DeviceEnumerator,
    direction: Direction,
    name: Option<&str>,
) -> Result<wasapi::Device, AudioError> {
    match name {
        None => enumerator.get_default_device(&direction).map_err(backend),
        Some(name) => enumerator
            .get_device_collection(&direction)
            .map_err(backend)?
            .get_device_with_name(name)
            .map_err(|_| AudioError::NoSuchDevice(name.to_owned())),
    }
}

pub(super) fn pcm16_wave(format: AudioFormat) -> WaveFormat {
    WaveFormat::new(
        16,
        16,
        &SampleType::Int,
        SAMPLE_RATE_HZ as usize,
        usize::from(format.channels),
        None,
    )
}
