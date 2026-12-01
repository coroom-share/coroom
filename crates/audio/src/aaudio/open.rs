use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

use ndk::audio as aa;

use super::render::{Renderer, StreamStatus};
use super::stream::{Spec, backend, frame_count, open_error, open_stream};
use super::{PlaybackSink, Playing};
use crate::platform::ring::Shared;
use crate::platform::tuning::BufferTuner;
use crate::{AudioError, MAX_FRAME_SAMPLES};

impl PlaybackSink {
    pub(super) fn open(&mut self, device: Option<i32>) -> Result<(), AudioError> {
        let spec = Spec {
            output: true,
            format: self.format,
            device_id: device,
        };
        let shared = Shared::new(self.format);
        let status = Arc::new(StreamStatus::default());
        let cell = Arc::new(OnceLock::new());
        let callbacks = || {
            let mut renderer = Renderer {
                pull: self.pull.clone(),
                shared: Arc::clone(&shared),
                status: Arc::clone(&status),
                granted: Arc::clone(&cell),
                tuner: None,
                format: self.format,
                scratch: [0; MAX_FRAME_SAMPLES],
                measured: None,
            };
            let data: aa::AudioStreamDataCallback = Box::new(move |stream, data, frames| {
                renderer.render(stream, data, frames);
                aa::AudioCallbackResult::Continue
            });
            let (status, shared) = (Arc::clone(&status), Arc::clone(&shared));
            let error: aa::AudioStreamErrorCallback = Box::new(move |_, err| {
                status.lost.store(true, Ordering::Release);
                shared.fail(if err == aa::AudioError::Disconnected {
                    AudioError::DeviceLost
                } else {
                    backend(format!("the output stream stopped ({err:?})"))
                });
            });
            Some((data, error))
        };
        let (stream, mut granted) = open_stream(
            &spec,
            &[
                aa::AudioSharingMode::Exclusive,
                aa::AudioSharingMode::Shared,
            ],
            callbacks,
        )?;
        let tuner = BufferTuner::new(granted.burst, granted.capacity, granted.buffer);
        let asked = i32::try_from(tuner.size()).unwrap_or(i32::MAX);
        match frame_count(stream.0.set_buffer_size_in_frames(asked)) {
            Ok(frames) => granted.buffer = frames,
            Err(err) => tracing::debug!(error = ?err, "AAudio did not change the buffer size"),
        }
        status
            .buffer_frames
            .store(granted.buffer, Ordering::Relaxed);
        let _ = cell.set(granted);
        stream
            .0
            .request_start()
            .map_err(|err| open_error(err, true))?;
        tracing::info!(
            sharing = ?granted.sharing,
            performance = ?granted.performance,
            device_id = granted.device_id,
            burst_frames = granted.burst,
            buffer_frames = granted.buffer,
            capacity_frames = granted.capacity,
            device = ?granted.device,
            pull = self.pull.is_some(),
            "AAudio output"
        );
        self.playing = Some(Playing {
            stream,
            shared,
            status,
            logged_buffer: granted.buffer,
        });
        Ok(())
    }
}
