use std::sync::Arc;
use std::sync::atomic::Ordering;

use ndk::audio as aa;

use super::render::StreamStatus;
use super::stream::Owned;
use crate::platform::ring::Shared;
use crate::{AudioError, DeviceCounters};

pub(super) struct Playing {
    pub(super) stream: Owned,
    pub(super) shared: Arc<Shared>,
    pub(super) status: Arc<StreamStatus>,
    pub(super) logged_buffer: usize,
}

impl Playing {
    pub(super) fn lost(&self) -> bool {
        self.status.lost.load(Ordering::Acquire)
            || self.stream.0.state() == aa::AudioStreamState::Disconnected
    }

    pub(super) fn reason(&self) -> AudioError {
        self.shared.failure().unwrap_or(AudioError::DeviceLost)
    }

    pub(super) fn counters(&self) -> DeviceCounters {
        let ring = self.shared.counters();
        DeviceCounters {
            underruns: ring.underruns + self.status.xruns.load(Ordering::Relaxed),
            overruns: ring.overruns,
        }
    }

    pub(super) fn log_buffer(&mut self) {
        let buffer = self.status.buffer_frames.load(Ordering::Relaxed);
        if buffer != self.logged_buffer {
            self.logged_buffer = buffer;
            tracing::debug!(
                buffer_frames = buffer,
                xruns = self.status.xruns.load(Ordering::Relaxed),
                "AAudio output buffer adjusted after underruns"
            );
        }
    }
}

pub(super) fn add(a: DeviceCounters, b: DeviceCounters) -> DeviceCounters {
    DeviceCounters {
        underruns: a.underruns + b.underruns,
        overruns: a.overruns + b.overruns,
    }
}
