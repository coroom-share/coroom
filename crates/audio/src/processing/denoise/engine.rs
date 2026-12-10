use std::collections::VecDeque;

use super::backend::Backend;
use crate::processing::NoiseQuality;
use crate::{AudioError, SAMPLES_PER_CHANNEL};

pub(super) const STANDARD_HOP: usize = 320;

pub(super) const ADVANCED_HOP: usize = 200;

pub(super) const fn priming(hop: usize) -> usize {
    let (mut a, mut b) = (SAMPLES_PER_CHANNEL, hop);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    hop - a
}

pub(super) struct Frames {
    hop: usize,
    pending: Vec<f32>,
    ready: VecDeque<f32>,
    output: Vec<f32>,
}

impl Frames {
    pub(super) fn new(hop: usize) -> Self {
        Self {
            hop,
            pending: Vec::with_capacity(SAMPLES_PER_CHANNEL + hop),
            ready: std::iter::repeat_n(0.0, priming(hop)).collect(),
            output: vec![0.0; hop],
        }
    }

    pub(super) fn process<E>(
        &mut self,
        frame: &mut [f32],
        mut enhance: impl FnMut(&[f32], &mut [f32]) -> Result<(), E>,
    ) -> Result<(), E> {
        self.pending.extend_from_slice(frame);
        let mut start = 0;
        while self.pending.len() - start >= self.hop {
            enhance(&self.pending[start..start + self.hop], &mut self.output)?;
            self.ready.extend(&self.output);
            start += self.hop;
        }
        self.pending.drain(..start);
        for sample in frame.iter_mut() {
            *sample = self.ready.pop_front().unwrap_or(0.0);
        }
        Ok(())
    }
}

pub(in crate::processing) struct Denoiser {
    frames: Frames,
    backend: Backend,
}

impl Denoiser {
    pub(in crate::processing) fn new(quality: NoiseQuality) -> Result<Option<Self>, AudioError> {
        Self::with(quality, Backend::load)
    }

    pub(super) fn with(
        quality: NoiseQuality,
        load: impl FnOnce(NoiseQuality) -> Result<Option<Backend>, AudioError>,
    ) -> Result<Option<Self>, AudioError> {
        let Some(backend) = load(quality)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            frames: Frames::new(backend.hop()),
            backend,
        }))
    }

    pub(in crate::processing) fn engine(&self) -> &'static str {
        self.backend.name()
    }

    pub(in crate::processing) fn process(&mut self, frame: &mut [f32]) -> Result<(), AudioError> {
        let backend = &mut self.backend;
        self.frames
            .process(frame, |input, output| backend.run(input, output))
    }
}
