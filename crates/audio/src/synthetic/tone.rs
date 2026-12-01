use std::time::Instant;

use crate::{
    AudioConfig, AudioError, AudioFormat, AudioSource, Captured, FRAME_DURATION,
    SAMPLES_PER_CHANNEL,
};

#[derive(Debug, Clone)]
pub struct ToneSource {
    freq: f64,
    amplitude: f64,
    channels: u16,
    paced: bool,
    origin: Option<Instant>,
    frame: u64,
}

impl ToneSource {
    pub fn new(freq: f64, channels: u16) -> Self {
        Self {
            freq,
            amplitude: 0.3,
            channels: channels.clamp(1, 2),
            paced: true,
            origin: None,
            frame: 0,
        }
    }

    pub fn with_amplitude(mut self, amplitude: f64) -> Self {
        self.amplitude = amplitude.clamp(0.0, 1.0);
        self
    }

    pub fn unpaced(mut self) -> Self {
        self.paced = false;
        self
    }

    pub fn frames_read(&self) -> u64 {
        self.frame
    }

    pub fn freq(&self) -> f64 {
        self.freq
    }
}

impl AudioSource for ToneSource {
    fn format(&self) -> AudioFormat {
        AudioFormat {
            sample_rate_hz: crate::SAMPLE_RATE_HZ,
            channels: self.channels,
        }
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        self.channels = config.format.channels.clamp(1, 2);
        self.origin = Some(Instant::now());
        self.frame = 0;
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        let origin = self.origin.ok_or(AudioError::Stopped)?;
        let captured_at = origin + FRAME_DURATION * self.frame as u32;
        let ready = captured_at + FRAME_DURATION;
        if self.paced {
            let now = Instant::now();
            if ready > now {
                std::thread::sleep(ready - now);
            }
        }
        let channels = usize::from(self.channels);
        out.clear();
        out.resize(SAMPLES_PER_CHANNEL * channels, 0);
        let first = self.frame * SAMPLES_PER_CHANNEL as u64;
        let step = 2.0 * std::f64::consts::PI * self.freq / f64::from(crate::SAMPLE_RATE_HZ);
        for (i, frame) in out.chunks_exact_mut(channels).enumerate() {
            let value = ((first + i as u64) as f64 * step).sin() * self.amplitude * 32_767.0;
            frame.fill(value as i16);
        }
        self.frame += 1;
        Ok(Captured {
            samples: out.len(),
            captured_at,
            channels: self.channels,
        })
    }

    fn stop(&mut self) {
        self.origin = None;
    }

    fn describe(&self) -> String {
        format!("synthetic tone of {} Hz", self.freq)
    }
}
