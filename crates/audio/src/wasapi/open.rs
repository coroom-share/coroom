use wasapi::{AudioClient, DeviceEnumerator, Direction, Handle, StreamMode};

use super::endpoint::{Endpoint, Io, backend, device, pcm16_wave};
use super::shared::{open_shared, render_pacing};
use super::{CAPTURE_BUFFER_HNS, RENDER_BUFFER_HNS};
use crate::follow::Flow;
use crate::platform::convert::DeviceFormat;
use crate::{AudioError, AudioFormat, SAMPLE_RATE_HZ};

pub(super) struct Opened {
    pub(super) client: AudioClient,
    pub(super) handle: Handle,
    pub(super) io: Io,
    pub(super) prefilled: u64,
    pub(super) device: DeviceFormat,
    pub(super) follows: Option<(Flow, Option<String>)>,
}

pub(super) fn open(endpoint: &Endpoint, format: AudioFormat) -> Result<Opened, AudioError> {
    let enumerator = DeviceEnumerator::new().map_err(backend)?;
    let wave = pcm16_wave(format);
    let ours = DeviceFormat::pcm16(usize::from(format.channels));
    let direction = match endpoint {
        Endpoint::Render(_) => Direction::Render,
        _ => Direction::Capture,
    };
    let classic = |mut client: AudioClient| -> Result<AudioClient, AudioError> {
        let mode = StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: match direction {
                Direction::Render => RENDER_BUFFER_HNS,
                Direction::Capture => CAPTURE_BUFFER_HNS,
            },
        };
        client
            .initialize_client(&wave, &direction, &mode)
            .map_err(backend)?;
        Ok(client)
    };
    let mut follows = None;
    let mut chosen = |direction: Direction, name: Option<&str>| {
        let found = device(&enumerator, direction, name)?;
        if name.is_none() {
            let flow = match direction {
                Direction::Render => Flow::Output,
                Direction::Capture => Flow::Input,
            };
            follows = Some((flow, found.get_id().ok()));
        }
        Ok::<_, AudioError>(found)
    };
    let (client, device, engine_period) = match endpoint {
        Endpoint::AllButSelf => {
            let client = match AudioClient::new_application_loopback_client(
                std::process::id(),
                false,
            ) {
                Ok(client) => client,
                Err(err) => {
                    tracing::warn!(
                        %err,
                        "no per-process loopback: the whole output is captured, including the voices \
                         coroom plays"
                    );
                    chosen(Direction::Render, None)?
                        .get_iaudioclient()
                        .map_err(backend)?
                }
            };
            (classic(client)?, ours, None)
        }
        Endpoint::ProcessTree(pid) => {
            let client =
                AudioClient::new_application_loopback_client(*pid, true).map_err(|err| {
                    AudioError::Unsupported(format!(
                        "could not open the loopback of process {pid} ({err}); it needs Windows 10 \
                     20348 or later and the process must exist"
                    ))
                })?;
            (classic(client)?, ours, None)
        }
        Endpoint::Capture(name) => open_shared(
            &chosen(Direction::Capture, name.as_deref())?,
            &wave,
            format,
            direction,
            classic,
        )?,
        Endpoint::Render(name) => open_shared(
            &chosen(Direction::Render, name.as_deref())?,
            &wave,
            format,
            direction,
            classic,
        )?,
    };
    let handle = client.set_get_eventhandle().map_err(backend)?;
    let mut prefilled = 0;
    let io = match direction {
        Direction::Render => {
            let render = client.get_audiorenderclient().map_err(backend)?;
            let mut pacing = render_pacing(&client, engine_period, device)?;
            let prefill = pacing.prefill();
            let silence = vec![0u8; prefill * device.bytes_per_frame()];
            render
                .write_to_device(prefill, &silence, None)
                .map_err(backend)?;
            prefilled = prefill as u64;
            Io::Render(render, pacing)
        }
        Direction::Capture => {
            match engine_period {
                Some(period) => tracing::info!(
                    period_frames = period,
                    period_ms = f64::from(period) * 1000.0 / f64::from(SAMPLE_RATE_HZ),
                    ?device,
                    "WASAPI capture in low-latency shared mode (IAudioClient3)"
                ),
                None => tracing::info!(?device, "WASAPI capture in classic shared mode"),
            }
            Io::Capture(client.get_audiocaptureclient().map_err(backend)?)
        }
    };
    client.start_stream().map_err(backend)?;
    Ok(Opened {
        client,
        handle,
        io,
        prefilled,
        device,
        follows,
    })
}
