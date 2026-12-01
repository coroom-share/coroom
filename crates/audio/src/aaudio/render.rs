use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, TryLockError};
use std::time::Duration;

use ndk::audio as aa;

use super::stream::{Granted, frame_count, monotonic_ns};
use crate::platform::ring::{Pull, Shared};
use crate::platform::tuning::{self, BufferTuner};
use crate::{AudioFormat, MAX_FRAME_SAMPLES, SAMPLE_RATE_HZ, SAMPLES_PER_CHANNEL};

#[derive(Debug, Default)]
pub(super) struct StreamStatus {
    pub(super) lost: AtomicBool,
    pub(super) xruns: AtomicU64,
    pub(super) buffer_frames: AtomicUsize,
}

pub(super) struct Renderer {
    pub(super) pull: Option<Arc<Mutex<Pull>>>,
    pub(super) shared: Arc<Shared>,
    pub(super) status: Arc<StreamStatus>,
    pub(super) granted: Arc<OnceLock<Granted>>,
    pub(super) tuner: Option<BufferTuner>,
    pub(super) format: AudioFormat,
    pub(super) scratch: [i16; MAX_FRAME_SAMPLES],
    pub(super) measured: Option<Duration>,
}

#[allow(unsafe_code)]
fn callback_bytes<'a>(data: *mut c_void, len: usize) -> Option<&'a mut [u8]> {
    if data.is_null() {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts_mut(data.cast::<u8>(), len) })
}

impl Renderer {
    pub(super) fn render(&mut self, stream: &aa::AudioStream, data: *mut c_void, frames: i32) {
        let Some(granted) = self.granted.get().copied() else {
            return;
        };
        let frames = usize::try_from(frames).unwrap_or(0);
        let Some(bytes) = callback_bytes(data, frames * granted.device.bytes_per_frame()) else {
            return;
        };
        let xruns = u64::try_from(stream.x_run_count()).unwrap_or(0);
        self.status.xruns.store(xruns, Ordering::Relaxed);
        let tuner = self.tuner.get_or_insert_with(|| {
            let mut tuner = BufferTuner::new(granted.burst, granted.capacity, granted.buffer);
            tuner.granted(granted.buffer);
            tuner
        });
        if let Some(size) = tuner.observe(xruns) {
            let asked = i32::try_from(size).unwrap_or(i32::MAX);
            if let Ok(frames) = frame_count(stream.set_buffer_size_in_frames(asked)) {
                tuner.granted(frames);
                self.status.buffer_frames.store(frames, Ordering::Relaxed);
            }
        }
        let next = stream.frames_written();
        let measured = stream
            .timestamp(aa::Clockid::Monotonic)
            .ok()
            .and_then(|stamp| {
                tuning::time_until_presented(
                    stamp.frame_position,
                    stamp.time_nanoseconds,
                    next,
                    monotonic_ns(),
                    SAMPLE_RATE_HZ,
                )
            });
        if measured.is_some() {
            self.measured = measured;
        }
        let channels = usize::from(self.format.channels);
        let delay = self.measured.unwrap_or_else(|| {
            let queued = usize::try_from(stream.buffer_size_in_frames()).unwrap_or(0);
            self.format.duration_of(queued * channels)
        });
        let mut pull = match &self.pull {
            Some(pull) => match pull.try_lock() {
                Ok(guard) => Some(guard),
                Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) => {
                    bytes.fill(0);
                    return;
                }
            },
            None => {
                self.shared
                    .delay_us
                    .store(delay.as_micros() as u64, Ordering::Relaxed);
                None
            }
        };
        let frame_bytes = granted.device.bytes_per_frame();
        let mut written = 0;
        let most = SAMPLES_PER_CHANNEL.min(MAX_FRAME_SAMPLES / channels.max(1));
        while written < frames {
            let chunk = (frames - written).min(most);
            let scratch = &mut self.scratch[..chunk * channels];
            let ahead = self.format.duration_of(written * channels);
            match pull.as_deref_mut() {
                Some(pull) => pull.fill(scratch, channels, delay + ahead),
                None => self.shared.pop_into(scratch),
            }
            let start = written * frame_bytes;
            if let Some(out) = bytes.get_mut(start..start + chunk * frame_bytes) {
                granted.device.encode(scratch, channels, out);
            }
            written += chunk;
        }
    }
}
