use std::collections::VecDeque;

use super::model::{ADVANCED, Model, STANDARD};
use super::stft::{BINS, Stft};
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
    stft: Stft,
    hop: usize,
    pending: Vec<f32>,
    ready: VecDeque<f32>,
    spectrum: Vec<f32>,
}

impl Frames {
    pub(super) fn new(hop: usize) -> Self {
        Self {
            stft: Stft::new(hop),
            hop,
            pending: Vec::with_capacity(SAMPLES_PER_CHANNEL + hop),
            ready: std::iter::repeat_n(0.0, priming(hop)).collect(),
            spectrum: vec![0.0; BINS * 2],
        }
    }

    pub(super) fn process<E>(
        &mut self,
        frame: &mut [f32],
        mut enhance: impl FnMut(&mut [f32]) -> Result<(), E>,
    ) -> Result<(), E> {
        self.pending.extend_from_slice(frame);
        let mut start = 0;
        while self.pending.len() - start >= self.hop {
            self.stft
                .analyze(&self.pending[start..start + self.hop], &mut self.spectrum);
            enhance(&mut self.spectrum)?;
            self.stft.synthesize(&self.spectrum, &mut self.ready);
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
    model: Model,
}

impl Denoiser {
    pub(in crate::processing) fn new(quality: NoiseQuality) -> Result<Option<Self>, AudioError> {
        let (bytes, hop) = match quality {
            NoiseQuality::Basic => return Ok(None),
            NoiseQuality::Standard => (STANDARD, STANDARD_HOP),
            NoiseQuality::Advanced => (ADVANCED, ADVANCED_HOP),
        };
        let model = Model::load(bytes).map_err(failed)?;
        Ok(Some(Self {
            frames: Frames::new(hop),
            model,
        }))
    }

    pub(in crate::processing) fn process(&mut self, frame: &mut [f32]) -> Result<(), AudioError> {
        let model = &mut self.model;
        self.frames
            .process(frame, |spectrum| model.run(spectrum))
            .map_err(failed)
    }
}

fn failed(err: impl std::fmt::Display) -> AudioError {
    AudioError::Backend(format!("noise suppression model: {err}"))
}
