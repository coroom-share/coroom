use std::time::Duration;

use ndk::audio as aa;

use super::STOP_TIMEOUT;
use crate::platform::convert::{DeviceFormat, Sample};
use crate::platform::tuning;
use crate::{AudioError, AudioFormat, SAMPLE_RATE_HZ};

pub(super) fn backend(what: impl std::fmt::Display) -> AudioError {
    AudioError::Backend(format!("AAudio: {what}"))
}

pub(super) fn open_error(err: aa::AudioError, output: bool) -> AudioError {
    match (output, err) {
        (_, aa::AudioError::NoService) => AudioError::Unsupported(
            "the Android audio service does not answer (AAudio: NoService)".to_owned(),
        ),
        (false, _) => AudioError::Unsupported(format!(
            "could not open the microphone (AAudio: {err:?}); does coroom have the microphone \
             permission? It is granted in the Android app settings"
        )),
        (true, _) => {
            AudioError::Unsupported(format!("could not open the audio output (AAudio: {err:?})"))
        }
    }
}

pub(super) fn monotonic_ns() -> i64 {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    Duration::try_from(now)
        .ok()
        .and_then(|since_boot| i64::try_from(since_boot.as_nanos()).ok())
        .unwrap_or(0)
}

pub(super) fn frame_count<T: TryInto<usize>>(
    result: aa::Result<T>,
) -> Result<usize, aa::AudioError> {
    match result {
        Ok(value) => Ok(value.try_into().unwrap_or(0)),
        Err(err) => tuning::frames_or_error(i32::from(err)).map_err(|_| err),
    }
}

pub(super) fn device_id(device: Option<&str>) -> Result<Option<i32>, AudioError> {
    match device {
        None => Ok(None),
        Some(name) => tuning::parse_device_id(name)
            .map(Some)
            .ok_or_else(|| AudioError::NoSuchDevice(name.to_owned())),
    }
}

pub(super) struct Owned(pub(super) aa::AudioStream);

#[allow(unsafe_code)]
unsafe impl Send for Owned {}

impl Drop for Owned {
    fn drop(&mut self) {
        let _ = self.0.request_stop();
        let _ = self.0.wait_for_state_change(
            aa::AudioStreamState::Stopping,
            i64::try_from(STOP_TIMEOUT.as_nanos()).unwrap_or(i64::MAX),
        );
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Granted {
    pub(super) device: DeviceFormat,
    pub(super) burst: usize,
    pub(super) capacity: usize,
    pub(super) buffer: usize,
    pub(super) sharing: aa::AudioSharingMode,
    pub(super) performance: aa::AudioPerformanceMode,
    pub(super) device_id: i32,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Spec {
    pub(super) output: bool,
    pub(super) format: AudioFormat,
    pub(super) device_id: Option<i32>,
}

pub(super) type Callbacks = (aa::AudioStreamDataCallback, aa::AudioStreamErrorCallback);

pub(super) fn builder(
    spec: &Spec,
    sharing: aa::AudioSharingMode,
    callbacks: Option<Callbacks>,
) -> aa::Result<aa::AudioStreamBuilder> {
    let mut builder = aa::AudioStreamBuilder::new()?
        .performance_mode(aa::AudioPerformanceMode::LowLatency)
        .sharing_mode(sharing)
        .format(aa::AudioFormat::PCM_I16)
        .sample_rate(SAMPLE_RATE_HZ as i32)
        .channel_count(i32::from(spec.format.channels));
    builder = if spec.output {
        let content = if spec.format.channels >= 2 {
            aa::AudioContentType::Movie
        } else {
            aa::AudioContentType::Speech
        };
        builder
            .direction(aa::AudioDirection::Output)
            .usage(aa::AudioUsage::Game)
            .content_type(content)
    } else {
        builder
            .direction(aa::AudioDirection::Input)
            .input_preset(aa::AudioInputPreset::VoiceCommunication)
    };
    if let Some(id) = spec.device_id {
        builder = builder.device_id(id);
    }
    if let Some((data, error)) = callbacks {
        builder = builder.data_callback(data).error_callback(error);
    }
    Ok(builder)
}

pub(super) fn granted(stream: &aa::AudioStream) -> Result<Granted, AudioError> {
    let rate = stream.sample_rate();
    if u32::try_from(rate).ok() != Some(SAMPLE_RATE_HZ) {
        return Err(AudioError::Unsupported(format!(
            "AAudio opened the stream at {rate} Hz (48 kHz was requested) and coroom does not resample"
        )));
    }
    let sample = match stream.format() {
        aa::AudioFormat::PCM_I16 => Sample::Int16,
        aa::AudioFormat::PCM_Float => Sample::Float32,
        other => {
            return Err(AudioError::Unsupported(format!(
                "AAudio opened the stream with {other:?} samples (PCM_I16 was requested)"
            )));
        }
    };
    let channels = usize::try_from(stream.channel_count())
        .ok()
        .filter(|channels| *channels > 0)
        .ok_or_else(|| backend("the stream does not report its channels"))?;
    Ok(Granted {
        device: DeviceFormat { sample, channels },
        burst: usize::try_from(stream.frames_per_burst()).unwrap_or(0),
        capacity: usize::try_from(stream.buffer_capacity_in_frames()).unwrap_or(0),
        buffer: usize::try_from(stream.buffer_size_in_frames()).unwrap_or(0),
        sharing: stream.sharing_mode(),
        performance: stream.performance_mode(),
        device_id: stream.device_id(),
    })
}

pub(super) fn open_stream(
    spec: &Spec,
    sharing: &[aa::AudioSharingMode],
    mut callbacks: impl FnMut() -> Option<Callbacks>,
) -> Result<(Owned, Granted), AudioError> {
    let mut last = aa::AudioError::Unavailable;
    for &mode in sharing {
        let opened = builder(spec, mode, callbacks()).and_then(aa::AudioStreamBuilder::open_stream);
        match opened {
            Ok(stream) => {
                let stream = Owned(stream);
                let granted = granted(&stream.0)?;
                return Ok((stream, granted));
            }
            Err(err) => {
                tracing::debug!(sharing = ?mode, error = ?err, "AAudio did not open the stream");
                last = err;
            }
        }
    }
    Err(open_error(last, spec.output))
}
