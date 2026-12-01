use std::ffi::c_void;
use std::time::{Duration, Instant};

use ndk::audio as aa;

use super::stream::{Granted, Owned, frame_count, monotonic_ns};
use crate::platform::ring::SILENCE_AFTER;
use crate::platform::tuning;
use crate::{AudioFormat, Captured, SAMPLE_RATE_HZ};

pub(super) struct Recording {
    pub(super) stream: Owned,
    pub(super) granted: Granted,
    pub(super) voice_preset: bool,
    pub(super) bytes: Vec<u8>,
    pub(super) underruns: u64,
    pub(super) overruns: u64,
}

impl Recording {
    #[allow(unsafe_code)]
    fn read_raw(&mut self, frames: usize, timeout: Duration) -> Result<usize, aa::AudioError> {
        let frame_bytes = self.granted.device.bytes_per_frame();
        let frames = frames.min(self.bytes.len() / frame_bytes);
        let count = i32::try_from(frames).unwrap_or(i32::MAX);
        let timeout = i64::try_from(timeout.as_nanos()).unwrap_or(i64::MAX);
        let result = unsafe {
            self.stream
                .0
                .read(self.bytes.as_mut_ptr().cast::<c_void>(), count, timeout)
        };
        frame_count(result)
    }

    pub(super) fn read(
        &mut self,
        format: AudioFormat,
        out: &mut Vec<i16>,
    ) -> Result<Captured, aa::AudioError> {
        let channels = usize::from(format.channels.max(1));
        let wanted = format.samples_per_frame() / channels;
        let stream = &self.stream.0;
        let mut skip =
            tuning::capture_backlog(stream.frames_written() - stream.frames_read(), wanted);
        if skip > 0 {
            self.overruns += 1;
        }
        while skip > 0 {
            let read = self.read_raw(skip.min(wanted), Duration::ZERO)?;
            if read == 0 {
                break;
            }
            skip -= read;
        }
        let read = self.read_raw(wanted, SILENCE_AFTER)?;
        let arrived = Instant::now();
        let now_ns = monotonic_ns();
        let stream = &self.stream.0;
        let first = stream.frames_read() - read as i64;
        let stamp = if read > 0 {
            stream.timestamp(aa::Clockid::Monotonic).ok()
        } else {
            None
        };
        let age = stamp
            .and_then(|stamp| {
                tuning::time_since_captured(
                    stamp.frame_position,
                    stamp.time_nanoseconds,
                    first,
                    now_ns,
                    SAMPLE_RATE_HZ,
                )
            })
            .unwrap_or_else(|| format.duration_of(read * channels));
        let captured_at = arrived.checked_sub(age).unwrap_or(arrived);
        let frame_bytes = self.granted.device.bytes_per_frame();
        self.granted
            .device
            .decode(&self.bytes[..read * frame_bytes], channels, out);
        if read < wanted {
            self.underruns += 1;
            out.resize(wanted * channels, 0);
        }
        Ok(Captured {
            samples: wanted * channels,
            captured_at,
            channels: format.channels,
        })
    }
}
