use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ndk::media::media_codec::AsyncNotifyCallback;
use ndk::media::media_format::MediaFormat;

use crate::mediacodec::decoder::{OutputEvent, OutputFormat};
use crate::mediacodec::info::{
    KEY_CROP_BOTTOM, KEY_CROP_LEFT, KEY_CROP_RIGHT, KEY_CROP_TOP, KEY_HEIGHT, KEY_WIDTH,
};

#[derive(Default)]
pub(super) struct Events {
    pub(super) inputs: VecDeque<usize>,
    pub(super) outputs: VecDeque<OutputEvent>,
    pub(super) format: OutputFormat,
    error: Option<String>,
}

#[derive(Default)]
pub(super) struct Shared {
    events: Mutex<Events>,
    ready: Condvar,
}

impl Shared {
    pub(super) fn lock(&self) -> MutexGuard<'_, Events> {
        self.events.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn wait_for<T>(
        &self,
        timeout: Duration,
        mut take: impl FnMut(&mut Events) -> Option<T>,
    ) -> Result<Option<T>, String> {
        let deadline = Instant::now() + timeout;
        let mut events = self.lock();
        loop {
            if let Some(err) = events.error.clone() {
                return Err(err);
            }
            if let Some(value) = take(&mut events) {
                return Ok(Some(value));
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(None);
            }
            events = self
                .ready
                .wait_timeout(events, remaining)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub(super) fn reset(&self) {
        let mut events = self.lock();
        events.inputs.clear();
        events.outputs.clear();
        events.error = None;
    }
}

fn output_format(format: &MediaFormat) -> OutputFormat {
    let crop = (|| {
        Some((
            format.i32(KEY_CROP_LEFT)?,
            format.i32(KEY_CROP_TOP)?,
            format.i32(KEY_CROP_RIGHT)?,
            format.i32(KEY_CROP_BOTTOM)?,
        ))
    })();
    OutputFormat {
        width: format.i32(KEY_WIDTH),
        height: format.i32(KEY_HEIGHT),
        crop,
    }
}

pub(super) fn callbacks(shared: &Arc<Shared>) -> AsyncNotifyCallback {
    let inputs = Arc::clone(shared);
    let outputs = Arc::clone(shared);
    let formats = Arc::clone(shared);
    let errors = Arc::clone(shared);
    AsyncNotifyCallback {
        on_input_available: Some(Box::new(move |index| {
            inputs.lock().inputs.push_back(index);
            inputs.ready.notify_all();
        })),
        on_output_available: Some(Box::new(move |index, info| {
            outputs.lock().outputs.push_back(OutputEvent::Frame {
                index,
                pts_us: u64::try_from(info.presentation_time_us()).unwrap_or(0),
                flags: info.flags(),
            });
            outputs.ready.notify_all();
        })),
        on_format_changed: Some(Box::new(move |format| {
            let mut events = formats.lock();
            events.format = output_format(format);
            events.outputs.push_back(OutputEvent::FormatChanged);
            drop(events);
            formats.ready.notify_all();
        })),
        on_error: Some(Box::new(move |error, action, detail| {
            let mut events = errors.lock();
            events.error = Some(format!(
                "MediaCodec: {error} ({}; recoverable: {}, transient: {})",
                detail.to_string_lossy(),
                action.is_recoverable(),
                action.is_transient()
            ));
            drop(events);
            errors.ready.notify_all();
        })),
    }
}
