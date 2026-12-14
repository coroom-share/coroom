use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use wasapi::{AudioClient, Handle, WasapiError};

use super::clock::{
    DeviceClock, capture_gap, duration_frames, frames_duration, qpc_to_instant, stream_latency,
};
use super::endpoint::Io;
use super::open::Opened;
use crate::platform::convert::DeviceFormat;
use crate::platform::ring::{Pull, Shared};
use crate::{AudioFormat, SAMPLES_PER_CHANNEL};

pub(super) struct Stream {
    pub(super) client: AudioClient,
    pub(super) handle: Handle,
    io: Io,
    device: DeviceFormat,
    format: AudioFormat,
    bytes: Vec<u8>,
    samples: Vec<i16>,
    decoded: Vec<i16>,
    clock: Option<DeviceClock>,
    latency: Option<Duration>,
    written: u64,
    last_event: Instant,
    rendered: bool,
    next_position: Option<u64>,
}

impl Stream {
    pub(super) fn new(opened: Opened, format: AudioFormat) -> Self {
        let channels = usize::from(format.channels);
        let frames_max = match &opened.io {
            Io::Render(_, pacing) => pacing.buffer.max(SAMPLES_PER_CHANNEL * 10),
            Io::Capture(_) => SAMPLES_PER_CHANNEL * 10,
        };
        Self {
            clock: DeviceClock::new(&opened.client),
            latency: stream_latency(&opened.client),
            bytes: vec![0u8; frames_max * opened.device.bytes_per_frame()],
            samples: vec![0i16; frames_max * channels],
            decoded: Vec::with_capacity(frames_max * channels),
            client: opened.client,
            handle: opened.handle,
            io: opened.io,
            device: opened.device,
            format,
            written: opened.prefilled,
            last_event: Instant::now(),
            rendered: false,
            next_position: None,
        }
    }

    pub(super) fn step(
        &mut self,
        event: bool,
        shared: &Shared,
        pull: &mut Option<Pull>,
    ) -> Result<(), WasapiError> {
        match &self.io {
            Io::Capture(_) if !event => Ok(()),
            Io::Capture(_) => self.capture(shared),
            Io::Render(..) => self.render(shared, pull),
        }
    }

    fn capture(&mut self, shared: &Shared) -> Result<(), WasapiError> {
        let Io::Capture(capture) = &self.io else {
            return Ok(());
        };
        let channels = usize::from(self.format.channels);
        let reference = self
            .clock
            .as_ref()
            .and_then(DeviceClock::read)
            .map(|(_, qpc, at)| (qpc, at));
        while capture.get_next_packet_size()?.is_some_and(|size| size > 0) {
            let (frames, info) = capture.read_from_device(&mut self.bytes)?;
            if frames == 0 {
                break;
            }
            let len = frames as usize * self.device.bytes_per_frame();
            let silent = info.flags.silent;
            if let Some(gap) = capture_gap(
                self.next_position,
                info.index,
                info.flags.data_discontinuity,
            ) {
                tracing::debug!(gap_frames = gap, "WASAPI capture with a gap");
                shared.push_gap(self.format, gap);
            }
            self.next_position = Some(info.index.saturating_add(u64::from(frames)));
            let captured_at = reference
                .filter(|_| !info.flags.timestamp_error && info.timestamp > 0)
                .and_then(|reference| qpc_to_instant(info.timestamp, reference));
            self.device
                .decode(&self.bytes[..len], channels, &mut self.decoded);
            shared.push(
                self.format,
                self.decoded
                    .iter()
                    .map(|&sample| if silent { 0 } else { sample }),
                captured_at,
            );
        }
        Ok(())
    }

    fn render(&mut self, shared: &Shared, pull: &mut Option<Pull>) -> Result<(), WasapiError> {
        let Io::Render(render, pacing) = &mut self.io else {
            return Ok(());
        };
        let channels = usize::from(self.format.channels);
        let padding = self.client.get_current_padding()? as usize;
        if padding == 0 && self.rendered {
            shared.note_underrun();
        }
        let now = Instant::now();
        let elapsed = duration_frames(now - self.last_event);
        self.last_event = now;
        let frames = pacing
            .frames_to_write(padding, elapsed)
            .min(self.samples.len() / channels);
        if frames == 0 {
            return Ok(());
        }
        let wanted = frames * channels;
        let (client, clock, latency) = (&self.client, &self.clock, self.latency);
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
        match pull {
            Some(pull) => pull.fill(&mut self.samples[..wanted], channels, ahead(self.written)),
            None => shared.pop_into(&mut self.samples[..wanted]),
        }
        let len = self
            .device
            .encode(&self.samples[..wanted], channels, &mut self.bytes);
        render.write_to_device(frames, &self.bytes[..len], None)?;
        self.written += frames as u64;
        self.rendered = true;
        if pull.is_none() {
            let us = ahead(self.written).as_micros() as u64;
            shared.delay_us.store(us, Ordering::Relaxed);
        }
        Ok(())
    }
}
