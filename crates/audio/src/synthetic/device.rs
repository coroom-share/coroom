use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::CaptureSink;
use super::recording::lock;
use crate::{AudioError, FRAME_DURATION, Render, SAMPLES_PER_CHANNEL};

impl CaptureSink {
    pub(super) fn start_device(&mut self, mut render: Render) -> Result<(), AudioError> {
        let frame = SAMPLES_PER_CHANNEL * usize::from(self.channels);
        let (latency, recording) = (self.latency, Arc::clone(&self.recording));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("synthetic-audio".into())
            .spawn(move || {
                let mut out = vec![0i16; frame];
                let mut start = Instant::now();
                let mut slot = 0u32;
                while !thread_stop.load(Ordering::Acquire) {
                    let at = start + FRAME_DURATION * slot;
                    let now = Instant::now();
                    if at > now {
                        std::thread::sleep(at - now);
                    } else if now - at > FRAME_DURATION {
                        lock(&recording).underruns += 1;
                        (start, slot) = (now, 0);
                        continue;
                    }
                    let played_at = at + latency;
                    out.fill(0);
                    render(&mut out, played_at);
                    let mut recording = lock(&recording);
                    let offset = recording.samples.len();
                    recording.samples.extend_from_slice(&out);
                    recording.writes.push((played_at, offset));
                    drop(recording);
                    slot += 1;
                }
            })
            .map_err(|err| AudioError::Backend(format!("could not create the thread: {err}")))?;
        self.device = Some((stop, thread));
        Ok(())
    }
}
