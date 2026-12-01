mod fallback;
mod vad;
mod voice;

#[cfg(test)]
mod tests;

pub use vad::Vad;
pub use voice::{RenderFeed, VoiceProcessor};

pub const VAD_HANGOVER_FRAMES: u32 = 30;

pub const VAD_ATTACK_FRAMES: u32 = 2;

pub const VAD_MIN_DBFS: f32 = -45.0;

const DIGITAL_SILENCE_DBFS: f32 = -100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessingOptions {
    pub noise_suppression: bool,
    pub gain_control: bool,
    pub echo_cancellation: bool,
}

impl Default for ProcessingOptions {
    fn default() -> Self {
        Self {
            noise_suppression: true,
            gain_control: true,
            echo_cancellation: true,
        }
    }
}

impl ProcessingOptions {
    pub const NONE: ProcessingOptions = ProcessingOptions {
        noise_suppression: false,
        gain_control: false,
        echo_cancellation: false,
    };

    pub fn without_platform(self, platform: crate::PlatformProcessing) -> ProcessingOptions {
        ProcessingOptions {
            noise_suppression: self.noise_suppression && !platform.noise_suppression,
            gain_control: self.gain_control && !platform.gain_control,
            echo_cancellation: self.echo_cancellation && !platform.echo_cancellation,
        }
    }
}

pub fn backend_label() -> &'static str {
    crate::platform::apm::LABEL
}

pub const VAD_FLOOR_WINDOW: usize = 150;

pub const VAD_MAX_FLOOR_DBFS: f32 = -40.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceFrame {
    pub speaking: bool,
    pub level_dbfs: f32,
}
