use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::clock::{
    DeviceClock, capture_gap, duration_frames, frames_duration, qpc_to_instant, stream_latency,
};
use super::endpoint::{Endpoint, Io, backend};
use super::open::{Opened, open};
use crate::platform::ring::{Pull, Shared};
use crate::{AudioError, AudioFormat, Render, SAMPLES_PER_CHANNEL};

pub(super) fn run(
    endpoint: Endpoint,
    format: AudioFormat,
    shared: Arc<Shared>,
    pull: Option<Render>,
    stop: Arc<AtomicBool>,
    ready: std::sync::mpsc::Sender<Result<(), AudioError>>,
) {
    match crate::realtime::promote_current_thread() {
        Ok(via) => tracing::debug!(via, "wasapi-audio in real time"),
        Err(reason) => tracing::debug!(%reason, "wasapi-audio without real time"),
    }
    let _ = wasapi::initialize_mta();
    let Opened {
        client,
        handle,
        mut io,
        prefilled,
        device,
    } = match open(&endpoint, format) {
        Ok(opened) => opened,
        Err(err) => {
            shared.fail(err.clone());
            let _ = ready.send(Err(err));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let channels = usize::from(format.channels);
    let bytes_per_frame = device.bytes_per_frame();
    let frames_max = match &io {
        Io::Render(_, pacing) => pacing.buffer.max(SAMPLES_PER_CHANNEL * 10),
        Io::Capture(_) => SAMPLES_PER_CHANNEL * 10,
    };
    let mut bytes = vec![0u8; frames_max * bytes_per_frame];
    let mut samples = vec![0i16; frames_max * channels];
    let mut decoded = Vec::with_capacity(frames_max * channels);
    let mut pull = pull.map(Pull::new);
    let clock = DeviceClock::new(&client);
    let latency = stream_latency(&client);
    let mut written = prefilled;
    let mut last_event = Instant::now();
    let mut rendered = false;
    let mut next_position: Option<u64> = None;
    while !stop.load(Ordering::Acquire) {
        let event = handle.wait_for_event(100);
        match &mut io {
            Io::Capture(capture) => {
                if event.is_err() {
                    continue;
                }
                let reference = clock
                    .as_ref()
                    .and_then(DeviceClock::read)
                    .map(|(_, qpc, at)| (qpc, at));
                loop {
                    match capture.get_next_packet_size() {
                        Ok(Some(0)) | Ok(None) => break,
                        Ok(Some(_)) => {}
                        Err(err) => {
                            shared.fail(backend(err));
                            return;
                        }
                    }
                    match capture.read_from_device(&mut bytes) {
                        Ok((0, _)) => break,
                        Ok((frames, info)) => {
                            let len = frames as usize * bytes_per_frame;
                            let silent = info.flags.silent;
                            if let Some(gap) = capture_gap(
                                next_position,
                                info.index,
                                info.flags.data_discontinuity,
                            ) {
                                tracing::debug!(gap_frames = gap, "WASAPI capture with a gap");
                                shared.push_gap(format, gap);
                            }
                            next_position = Some(info.index.saturating_add(u64::from(frames)));
                            let captured_at = reference
                                .filter(|_| !info.flags.timestamp_error && info.timestamp > 0)
                                .and_then(|reference| qpc_to_instant(info.timestamp, reference));
                            device.decode(&bytes[..len], channels, &mut decoded);
                            shared.push(
                                format,
                                decoded
                                    .iter()
                                    .map(|&sample| if silent { 0 } else { sample }),
                                captured_at,
                            );
                        }
                        Err(err) => {
                            shared.fail(backend(err));
                            return;
                        }
                    }
                }
            }
            Io::Render(render, pacing) => {
                let padding = match client.get_current_padding() {
                    Ok(frames) => frames as usize,
                    Err(err) => {
                        shared.fail(backend(err));
                        return;
                    }
                };
                if padding == 0 && rendered {
                    shared.note_underrun();
                }
                let now = Instant::now();
                let elapsed = duration_frames(now - last_event);
                last_event = now;
                let frames = pacing
                    .frames_to_write(padding, elapsed)
                    .min(samples.len() / channels);
                if frames == 0 {
                    continue;
                }
                let wanted = frames * channels;
                let ahead = |written: u64| match clock.as_ref().and_then(DeviceClock::read) {
                    Some((position, _, at)) => {
                        let pending = frames_duration(written.saturating_sub(position));
                        (at + pending).saturating_duration_since(Instant::now())
                    }
                    None => {
                        let queued = client
                            .get_current_padding()
                            .map_or(padding as u64, u64::from);
                        frames_duration(queued) + latency.unwrap_or_default()
                    }
                };
                match &mut pull {
                    Some(pull) => {
                        let delay = ahead(written);
                        pull.fill(&mut samples[..wanted], channels, delay);
                    }
                    None => shared.pop_into(&mut samples[..wanted]),
                }
                let len = device.encode(&samples[..wanted], channels, &mut bytes);
                if let Err(err) = render.write_to_device(frames, &bytes[..len], None) {
                    shared.fail(backend(err));
                    return;
                }
                written += frames as u64;
                rendered = true;
                if pull.is_none() {
                    let us = ahead(written).as_micros() as u64;
                    shared.delay_us.store(us, Ordering::Relaxed);
                }
            }
        }
    }
    let _ = client.stop_stream();
}
