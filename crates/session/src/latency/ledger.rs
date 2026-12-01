use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::audio::AudioInner;
use super::{FrameTimeline, InputLatency, STAGES, Stage};

mod audio;
mod summary;

#[derive(Debug, Default)]
struct Inner {
    frames: BTreeMap<u64, [Option<Instant>; STAGES]>,
    marks_total: [u64; STAGES],
    drops: [u64; STAGES],
    encoded: VecDeque<(Instant, u64)>,
    video: Option<String>,
    copies: [(u64, u64); STAGES],
    input: VecDeque<u64>,
    input_stages: [VecDeque<u64>; 3],
    input_counts: (u64, u64),
    input_report: Option<InputLatency>,
    decode_errors: u64,
}

#[derive(Debug, Default)]
pub struct LatencyLedger {
    inner: Mutex<Inner>,
    audio: Mutex<AudioInner>,
}

fn push_bounded<T>(ring: &mut VecDeque<T>, value: T) {
    ring.push_back(value);
    while ring.len() > LatencyLedger::WINDOW {
        ring.pop_front();
    }
}

impl LatencyLedger {
    pub const WINDOW: usize = 4096;

    pub const RECENT: Duration = Duration::from_secs(1);

    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_video(&self, video: impl Into<String>) {
        self.lock().video = Some(video.into());
    }

    pub fn mark(&self, frame_id: u64, stage: Stage, at: Instant) {
        let mut inner = self.lock();
        inner.marks_total[stage.index()] += 1;
        if inner.frames.len() >= Self::WINDOW
            && inner
                .frames
                .first_key_value()
                .is_some_and(|(&oldest, _)| frame_id < oldest)
        {
            return;
        }
        inner.frames.entry(frame_id).or_default()[stage.index()] = Some(at);
        while inner.frames.len() > Self::WINDOW {
            inner.frames.pop_first();
        }
    }

    pub fn timeline(&self, frame_id: u64) -> Option<FrameTimeline> {
        let inner = self.lock();
        inner.frames.get(&frame_id).map(|marks| FrameTimeline {
            frame_id,
            marks: *marks,
        })
    }

    pub fn video_pairs_since(&self, next: &mut u64, mut f: impl FnMut(Instant, Instant)) {
        let inner = self.lock();
        let newest = inner.frames.last_key_value().map_or(0, |(id, _)| *id);
        for (&id, marks) in inner.frames.range(*next..) {
            match (
                marks[Stage::Captured.index()],
                marks[Stage::Presented.index()],
            ) {
                (Some(captured), Some(presented)) => {
                    f(captured, presented);
                    *next = id + 1;
                }
                _ if id + 30 < newest => *next = id + 1,
                _ => break,
            }
        }
    }

    pub fn timelines(&self) -> Vec<FrameTimeline> {
        let inner = self.lock();
        inner
            .frames
            .iter()
            .map(|(&frame_id, marks)| FrameTimeline {
                frame_id,
                marks: *marks,
            })
            .collect()
    }

    pub fn record_drop(&self, stage: Stage) {
        self.lock().drops[stage.index()] += 1;
    }

    pub fn record_decode_error(&self) {
        self.lock().decode_errors += 1;
    }

    pub fn record_cpu_copies(&self, stage: Stage, copies: u32) {
        let mut inner = self.lock();
        let entry = &mut inner.copies[stage.index()];
        entry.0 += 1;
        entry.1 += u64::from(copies);
    }

    pub fn record_encoded_bytes(&self, bytes: u64) {
        self.record_encoded_bytes_at(bytes, Instant::now());
    }

    pub fn record_encoded_bytes_at(&self, bytes: u64, at: Instant) {
        push_bounded(&mut self.lock().encoded, (at, bytes));
    }

    pub fn record_input_latency(&self, us: u64, queue_us: u64, network_us: u64, inject_us: u64) {
        let mut inner = self.lock();
        push_bounded(&mut inner.input, us);
        for (stage, value) in inner
            .input_stages
            .iter_mut()
            .zip([queue_us, network_us, inject_us])
        {
            push_bounded(stage, value);
        }
    }

    pub fn set_input_counts(&self, applied: u64, dropped: u64) {
        self.lock().input_counts = (applied, dropped);
    }

    pub fn set_input_report(&self, report: InputLatency) {
        self.lock().input_report = Some(report);
    }
}
