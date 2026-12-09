use std::collections::VecDeque;
use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

pub(super) const FFT: usize = 1024;

pub(super) const BINS: usize = FFT / 2 + 1;

pub(super) struct Stft {
    hop: usize,
    window: Vec<f32>,
    envelope: Vec<f32>,
    history: Vec<f32>,
    overlap: Vec<f32>,
    time: Vec<f32>,
    bins: Vec<Complex<f32>>,
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
}

impl Stft {
    pub(super) fn new(hop: usize) -> Self {
        let window: Vec<f32> = (0..FFT)
            .map(|n| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * n as f32 / FFT as f32).cos())
            .collect();
        let envelope = (0..hop)
            .map(|offset| {
                (offset..FFT)
                    .step_by(hop)
                    .map(|n| window[n] * window[n])
                    .sum()
            })
            .collect();
        let mut planner = RealFftPlanner::<f32>::new();
        Self {
            hop,
            window,
            envelope,
            history: vec![0.0; FFT],
            overlap: vec![0.0; FFT],
            time: vec![0.0; FFT],
            bins: vec![Complex::default(); BINS],
            forward: planner.plan_fft_forward(FFT),
            inverse: planner.plan_fft_inverse(FFT),
        }
    }

    pub(super) fn analyze(&mut self, input: &[f32], spectrum: &mut [f32]) {
        self.history.copy_within(self.hop.., 0);
        self.history[FFT - self.hop..].copy_from_slice(input);
        for ((time, sample), window) in self.time.iter_mut().zip(&self.history).zip(&self.window) {
            *time = sample * window;
        }
        let _ = self.forward.process(&mut self.time, &mut self.bins);
        for (pair, bin) in spectrum.as_chunks_mut::<2>().0.iter_mut().zip(&self.bins) {
            *pair = [bin.re, bin.im];
        }
    }

    pub(super) fn synthesize(&mut self, spectrum: &[f32], output: &mut VecDeque<f32>) {
        for (bin, pair) in self.bins.iter_mut().zip(spectrum.as_chunks::<2>().0) {
            *bin = Complex::new(pair[0], pair[1]);
        }
        self.bins[0].im = 0.0;
        self.bins[BINS - 1].im = 0.0;
        let _ = self.inverse.process(&mut self.bins, &mut self.time);
        for ((sum, time), window) in self.overlap.iter_mut().zip(&self.time).zip(&self.window) {
            *sum += time / FFT as f32 * window;
        }
        output.extend(
            self.overlap
                .iter()
                .zip(&self.envelope)
                .map(|(sum, weight)| sum / weight),
        );
        self.overlap.copy_within(self.hop.., 0);
        self.overlap[FFT - self.hop..].fill(0.0);
    }
}
