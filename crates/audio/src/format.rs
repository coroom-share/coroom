use std::time::{Duration, Instant};

use crate::{DEVICE_LATENCY, FRAME_DURATION_MS, SAMPLE_RATE_HZ};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
}

impl AudioFormat {
    pub const GAME: AudioFormat = AudioFormat {
        sample_rate_hz: SAMPLE_RATE_HZ,
        channels: 2,
    };

    pub const VOICE: AudioFormat = AudioFormat {
        sample_rate_hz: SAMPLE_RATE_HZ,
        channels: 1,
    };

    pub const fn samples_per_frame(self) -> usize {
        (self.sample_rate_hz / 1000 * FRAME_DURATION_MS) as usize * self.channels as usize
    }

    pub fn duration_of(self, samples: usize) -> Duration {
        let frames = samples / usize::from(self.channels.max(1));
        Duration::from_micros(frames as u64 * 1_000_000 / u64::from(self.sample_rate_hz.max(1)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioConfig {
    pub format: AudioFormat,
    pub device: Option<String>,
    pub latency: Duration,
}

impl AudioConfig {
    pub fn game() -> Self {
        Self {
            format: AudioFormat::GAME,
            device: None,
            latency: DEVICE_LATENCY,
        }
    }

    pub fn voice() -> Self {
        Self {
            format: AudioFormat::VOICE,
            device: None,
            latency: DEVICE_LATENCY,
        }
    }

    pub fn with_device(mut self, device: Option<String>) -> Self {
        self.device = device;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Captured {
    pub samples: usize,
    pub captured_at: Instant,
    pub channels: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Played {
    pub played_at_estimate: Instant,
}
