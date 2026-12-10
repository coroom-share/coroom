use super::denoise::Denoiser;
use super::{NoiseQuality, ProcessingOptions};
use crate::AudioError;

pub struct NoiseStage {
    pub(super) quality: NoiseQuality,
    pub(super) denoiser: Option<Denoiser>,
}

impl std::fmt::Debug for NoiseStage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NoiseStage")
            .field("quality", &self.quality)
            .field("engine", &self.denoiser.as_ref().map(Denoiser::engine))
            .finish()
    }
}

impl NoiseStage {
    pub fn load(quality: NoiseQuality) -> Result<Self, AudioError> {
        let wanted = ProcessingOptions {
            noise_quality: quality,
            ..ProcessingOptions::default()
        };
        let denoiser = match wanted.uses_model() {
            true => Denoiser::new(quality)?,
            false => None,
        };
        Ok(Self { quality, denoiser })
    }

    pub fn quality(&self) -> NoiseQuality {
        self.quality
    }
}

pub(super) fn split(
    options: ProcessingOptions,
    model: bool,
) -> (ProcessingOptions, ProcessingOptions) {
    if !model {
        return (options, ProcessingOptions::NONE);
    }
    (
        ProcessingOptions {
            echo_cancellation: options.echo_cancellation,
            ..ProcessingOptions::NONE
        },
        ProcessingOptions {
            gain_control: options.gain_control,
            ..ProcessingOptions::NONE
        },
    )
}
