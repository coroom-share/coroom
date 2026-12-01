use crate::{MAX_FRAME_SAMPLES, SAMPLE_RATE_HZ, SAMPLES_PER_CHANNEL};

pub const ATTACK_MS: u32 = 1;

pub const RELEASE_MS: u32 = 100;

pub const MAX_SOURCES: usize = 32;

const LOOKAHEAD: usize = (SAMPLE_RATE_HZ * ATTACK_MS / 1_000) as usize;

const ATTACK_STEP: f32 = 1_000.0 / (SAMPLE_RATE_HZ as f32 * ATTACK_MS as f32);

const RELEASE_STEP: f32 = 1_000.0 / (SAMPLE_RATE_HZ as f32 * RELEASE_MS as f32);

#[derive(Debug, Clone)]
pub struct Mixer {
    channels: usize,
    acc: [f32; MAX_FRAME_SAMPLES],
    gains: [(u32, f32); MAX_SOURCES],
    gains_len: usize,
    added: usize,
    master: f32,
    limiter: f32,
    envelope: [f32; SAMPLES_PER_CHANNEL],
}

impl Mixer {
    pub fn new(channels: u16) -> Self {
        Self {
            channels: usize::from(channels.clamp(1, 2)),
            acc: [0.0; MAX_FRAME_SAMPLES],
            gains: [(0, 1.0); MAX_SOURCES],
            gains_len: 0,
            added: 0,
            master: 1.0,
            limiter: 1.0,
            envelope: [1.0; SAMPLES_PER_CHANNEL],
        }
    }

    pub fn channels(&self) -> u16 {
        self.channels as u16
    }

    pub fn set_gain(&mut self, source: u32, gain: f32) {
        let gain = gain.max(0.0);
        if let Some(entry) = self.gains[..self.gains_len]
            .iter_mut()
            .find(|(id, _)| *id == source)
        {
            entry.1 = gain;
        } else if self.gains_len < MAX_SOURCES {
            self.gains[self.gains_len] = (source, gain);
            self.gains_len += 1;
        }
    }

    pub fn gain(&self, source: u32) -> f32 {
        self.gains[..self.gains_len]
            .iter()
            .find(|(id, _)| *id == source)
            .map_or(1.0, |(_, gain)| *gain)
    }

    pub fn set_master(&mut self, gain: f32) {
        self.master = gain.max(0.0);
    }

    pub fn limiter_gain(&self) -> f32 {
        self.limiter
    }

    fn frame_len(&self) -> usize {
        SAMPLES_PER_CHANNEL * self.channels
    }

    pub fn begin(&mut self) {
        let len = self.frame_len();
        self.acc[..len].fill(0.0);
        self.added = 0;
    }

    pub fn added(&self) -> usize {
        self.added
    }

    pub fn add(&mut self, source: u32, samples: &[i16], channels: u16) {
        let gain = self.gain(source);
        if gain == 0.0 {
            return;
        }
        let out_channels = self.channels;
        let len = self.frame_len();
        match (channels, out_channels) {
            (1, 2) => {
                for (frame, sample) in self.acc[..len]
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(samples.iter().take(SAMPLES_PER_CHANNEL))
                {
                    let v = f32::from(*sample) * gain;
                    frame[0] += v;
                    frame[1] += v;
                }
            }
            (2, 1) => {
                for (out, frame) in self.acc[..len]
                    .iter_mut()
                    .zip(samples.as_chunks::<2>().0.iter().take(SAMPLES_PER_CHANNEL))
                {
                    *out += (f32::from(frame[0]) + f32::from(frame[1])) * 0.5 * gain;
                }
            }
            _ => {
                for (out, sample) in self.acc[..len].iter_mut().zip(samples) {
                    *out += f32::from(*sample) * gain;
                }
            }
        }
        self.added += 1;
    }

    pub fn finish(&mut self, out: &mut [i16]) {
        let channels = self.channels;
        let len = self.frame_len();
        let master = self.master;
        let mut over = false;
        for (need, frame) in self
            .envelope
            .iter_mut()
            .zip(self.acc[..len].chunks_exact(channels))
        {
            *need = frame
                .iter()
                .map(|value| headroom(value * master))
                .fold(1.0, f32::min);
            over |= *need < 1.0;
        }
        if !over && self.limiter >= 1.0 {
            for (out, value) in out.iter_mut().zip(&self.acc[..len]) {
                *out = to_i16(value * master);
            }
            return;
        }
        for n in 0..SAMPLES_PER_CHANNEL {
            let end = (n + LOOKAHEAD).min(SAMPLES_PER_CHANNEL);
            self.envelope[n] = self.envelope[n..end].iter().copied().fold(1.0, f32::min);
        }
        let mut ahead = 1.0f32;
        for need in self.envelope.iter_mut().rev() {
            ahead = need.min(ahead + ATTACK_STEP);
            *need = ahead;
        }
        let mut gain = self.limiter;
        for (need, (outs, values)) in self.envelope.iter().zip(
            out.chunks_mut(channels)
                .zip(self.acc[..len].chunks_exact(channels)),
        ) {
            gain = (gain + RELEASE_STEP).min(*need);
            for (out, value) in outs.iter_mut().zip(values) {
                *out = to_i16(value * master * gain);
            }
        }
        self.limiter = gain;
    }
}

fn headroom(value: f32) -> f32 {
    if value > f32::from(i16::MAX) {
        f32::from(i16::MAX) / value
    } else if value < f32::from(i16::MIN) {
        f32::from(i16::MIN) / value
    } else {
        1.0
    }
}

fn to_i16(value: f32) -> i16 {
    value
        .round()
        .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
}

#[cfg(test)]
mod tests;
