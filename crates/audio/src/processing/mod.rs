mod denoise;
mod fallback;
mod stage;
mod vad;
mod voice;

#[cfg(test)]
mod stage_tests;
#[cfg(test)]
mod tests;

pub use stage::NoiseStage;
pub use vad::Vad;
pub use voice::{RenderFeed, VoiceProcessor};

pub const VAD_HANGOVER_FRAMES: u32 = 30;

pub const VAD_ATTACK_FRAMES: u32 = 2;

pub const VAD_MIN_DBFS: f32 = -45.0;

const DIGITAL_SILENCE_DBFS: f32 = -100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoiseQuality {
    Basic,
    #[default]
    Standard,
    Advanced,
}

impl NoiseQuality {
    pub const ALL: [NoiseQuality; 3] = [Self::Basic, Self::Standard, Self::Advanced];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessingOptions {
    pub noise_suppression: bool,
    pub noise_quality: NoiseQuality,
    pub gain_control: bool,
    pub echo_cancellation: bool,
}

impl Default for ProcessingOptions {
    fn default() -> Self {
        Self {
            noise_suppression: true,
            noise_quality: NoiseQuality::Standard,
            gain_control: true,
            echo_cancellation: true,
        }
    }
}

impl ProcessingOptions {
    pub const NONE: ProcessingOptions = ProcessingOptions {
        noise_suppression: false,
        noise_quality: NoiseQuality::Standard,
        gain_control: false,
        echo_cancellation: false,
    };

    pub fn is_none(self) -> bool {
        !(self.noise_suppression || self.gain_control || self.echo_cancellation)
    }

    pub fn uses_model(self) -> bool {
        denoise::ENABLED && self.noise_suppression && self.noise_quality != NoiseQuality::Basic
    }

    pub fn without_platform(self, platform: crate::PlatformProcessing) -> ProcessingOptions {
        ProcessingOptions {
            noise_suppression: self.noise_suppression && !platform.noise_suppression,
            noise_quality: self.noise_quality,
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
