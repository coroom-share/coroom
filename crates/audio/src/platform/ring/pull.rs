use std::time::{Duration, Instant};

use crate::{Render, SAMPLE_RATE_HZ};

pub(crate) struct Pull {
    render: Render,
    frame: [i16; crate::MAX_FRAME_SAMPLES],
    len: usize,
    pos: usize,
}

impl Pull {
    pub(crate) fn new(render: Render) -> Self {
        Self {
            render,
            frame: [0; crate::MAX_FRAME_SAMPLES],
            len: 0,
            pos: 0,
        }
    }

    pub(crate) fn fill(&mut self, out: &mut [i16], channels: usize, delay: Duration) {
        let frame_len = crate::SAMPLES_PER_CHANNEL * channels;
        let now = Instant::now();
        let mut written = 0;
        while written < out.len() {
            if self.pos == self.len {
                let ahead = Duration::from_micros(
                    (written / channels) as u64 * 1_000_000 / u64::from(SAMPLE_RATE_HZ),
                );
                let frame = &mut self.frame[..frame_len];
                frame.fill(0);
                (self.render)(frame, now + delay + ahead);
                (self.len, self.pos) = (frame_len, 0);
            }
            let n = (self.len - self.pos).min(out.len() - written);
            out[written..written + n].copy_from_slice(&self.frame[self.pos..self.pos + n]);
            self.pos += n;
            written += n;
        }
    }
}
