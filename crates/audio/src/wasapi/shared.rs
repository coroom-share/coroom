use wasapi::{AudioClient, Direction, SampleType, TimingMode, WaveFormat};

use super::clock::stream_latency;
use super::endpoint::backend;
use crate::pacing::{Pacing, hns_to_frames};
use crate::platform::convert::{DeviceFormat, Sample as DeviceSample};
use crate::{AudioError, AudioFormat, SAMPLE_RATE_HZ};

pub(super) fn open_shared(
    device: &wasapi::Device,
    wave: &WaveFormat,
    format: AudioFormat,
    direction: Direction,
    classic: impl Fn(AudioClient) -> Result<AudioClient, AudioError>,
) -> Result<(AudioClient, DeviceFormat, Option<u32>), AudioError> {
    let ours = DeviceFormat::pcm16(usize::from(format.channels));
    match low_latency(device, wave) {
        Ok((client, period)) => return Ok((client, ours, Some(period))),
        Err(reason) => tracing::debug!(
            ?direction,
            %reason,
            "no low latency with S16 at 48 kHz: trying the mix format"
        ),
    }
    let mix = device
        .get_iaudioclient()
        .map_err(|err| err.to_string())
        .and_then(|client| client.get_mixformat().map_err(|err| err.to_string()))
        .and_then(|mix| mix_device_format(&mix).map(|device| (mix, device)));
    match mix {
        Ok((mix, mix_device)) => match low_latency(device, &mix) {
            Ok((client, period)) => return Ok((client, mix_device, Some(period))),
            Err(reason) => tracing::debug!(
                ?direction,
                %reason,
                ?mix_device,
                "no low latency with the mix format: classic shared mode"
            ),
        },
        Err(reason) => tracing::debug!(
            ?direction,
            %reason,
            "the mix format cannot be converted here: classic shared mode"
        ),
    }
    let client = classic(device.get_iaudioclient().map_err(backend)?)?;
    Ok((client, ours, None))
}

fn low_latency(device: &wasapi::Device, wave: &WaveFormat) -> Result<(AudioClient, u32), String> {
    let mut client = device
        .get_iaudioclient()
        .map_err(|err| format!("IAudioClient: {err}"))?;
    let periods = client
        .get_shared_mode_engine_period(wave)
        .map_err(|err| format!("GetSharedModeEnginePeriod: {err}"))?;
    if periods.min == 0 {
        return Err("the engine does not report its minimum period".to_owned());
    }
    let locked = client
        .get_current_shared_mode_engine_period()
        .ok()
        .map(|(_, period)| period)
        .filter(|period| *period > 0 && *period != periods.min);
    let mut attempts = vec![("minimum", periods.min)];
    if let Some(current) = locked {
        attempts.push(("current", current));
    }
    let mut failures = Vec::new();
    for (which, requested) in attempts {
        match client.initialize_shared_audio_stream(wave, TimingMode::Events, requested) {
            Ok(()) => {
                let current = client
                    .get_current_shared_mode_engine_period()
                    .ok()
                    .map(|(_, period)| period)
                    .filter(|period| *period > 0)
                    .unwrap_or(requested);
                tracing::debug!(
                    default = periods.default,
                    fundamental = periods.fundamental,
                    min = periods.min,
                    max = periods.max,
                    requested,
                    which,
                    period = current,
                    "audio engine periods (frames)"
                );
                return Ok((client, current));
            }
            Err(err) => {
                failures.push(format!(
                    "InitializeSharedAudioStream with {requested} frames ({which}): {err}"
                ));
                client = device
                    .get_iaudioclient()
                    .map_err(|err| format!("IAudioClient: {err}"))?;
            }
        }
    }
    Err(failures.join("; "))
}

fn mix_device_format(mix: &WaveFormat) -> Result<DeviceFormat, String> {
    if mix.get_samplespersec() != SAMPLE_RATE_HZ {
        return Err(format!("the mix runs at {} Hz", mix.get_samplespersec()));
    }
    let channels = usize::from(mix.get_nchannels());
    if channels == 0 {
        return Err("the mix has no channels".to_owned());
    }
    let kind = mix.get_subformat().map_err(|err| err.to_string())?;
    let sample = match (kind, mix.get_bitspersample()) {
        (SampleType::Float, 32) => DeviceSample::Float32,
        (SampleType::Int, 16) => DeviceSample::Int16,
        (SampleType::Int, 32) => DeviceSample::Int32 {
            valid_bits: mix.get_validbitspersample(),
        },
        (kind, bits) => return Err(format!("{kind:?} samples of {bits} bits")),
    };
    Ok(DeviceFormat { sample, channels })
}

pub(super) fn render_pacing(
    client: &AudioClient,
    engine_period: Option<u32>,
    device: DeviceFormat,
) -> Result<Pacing, AudioError> {
    let buffer = client.get_buffer_size().map_err(backend)? as usize;
    let (period_hns, min_period_hns) = client.get_device_period().unwrap_or((0, 0));
    let period = match engine_period {
        Some(frames) => frames as usize,
        None => hns_to_frames(period_hns),
    };
    let pacing = Pacing::new(buffer, period);
    let latency_hns = stream_latency(client).map_or(0, |latency| latency.as_nanos() / 100);
    tracing::info!(
        buffer_frames = buffer,
        period_frames = pacing.period,
        period_ms = pacing.period as f64 * 1000.0 / f64::from(SAMPLE_RATE_HZ),
        target_frames = pacing.target,
        low_latency = engine_period.is_some(),
        ?device,
        latency_hns,
        "WASAPI output ({})",
        if engine_period.is_some() {
            "low-latency shared mode, IAudioClient3"
        } else {
            "classic shared mode"
        }
    );
    match client.get_mixformat() {
        Ok(mix) => tracing::debug!(
            period_hns,
            min_period_hns,
            mix_rate_hz = mix.get_samplespersec(),
            mix_channels = mix.get_nchannels(),
            mix_bits = mix.get_bitspersample(),
            "engine mix format"
        ),
        Err(err) => {
            tracing::debug!(period_hns, min_period_hns, error = %err, "no mix format")
        }
    }
    Ok(pacing)
}
