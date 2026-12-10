use coroom_denoise::{Enhancer, Error, Variant};

use super::engine::{ADVANCED_HOP, STANDARD_HOP};
use super::model::Model;
use super::stft::{BINS, Stft};
use crate::AudioError;
use crate::processing::NoiseQuality;

pub(super) enum Backend {
    Int8(Box<Enhancer>),
    Tract(Box<Tract>),
}

pub(super) struct Tract {
    stft: Stft,
    spectrum: Vec<f32>,
    model: Model,
}

fn variant(quality: NoiseQuality) -> Option<(Variant, usize)> {
    match quality {
        NoiseQuality::Basic => None,
        NoiseQuality::Standard => Some((Variant::Medium, STANDARD_HOP)),
        NoiseQuality::Advanced => Some((Variant::Large, ADVANCED_HOP)),
    }
}

impl Backend {
    pub(super) fn load(quality: NoiseQuality) -> Result<Option<Self>, AudioError> {
        let Some((model, _)) = variant(quality) else {
            return Ok(None);
        };
        match Enhancer::bundled(model) {
            Ok(enhancer) => Ok(Some(Self::Int8(Box::new(enhancer)))),
            Err(Error::Unsupported) => Self::tract(quality),
            Err(err) => Err(failed(err)),
        }
    }

    pub(super) fn tract(quality: NoiseQuality) -> Result<Option<Self>, AudioError> {
        let Some((model, hop)) = variant(quality) else {
            return Ok(None);
        };
        Ok(Some(Self::Tract(Box::new(Tract {
            stft: Stft::new(hop),
            spectrum: vec![0.0; BINS * 2],
            model: Model::load(model.model()).map_err(failed)?,
        }))))
    }

    pub(super) fn hop(&self) -> usize {
        match self {
            Self::Int8(enhancer) => enhancer.frame_size(),
            Self::Tract(tract) => tract.stft.hop(),
        }
    }

    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Int8(enhancer) => enhancer.tier().name(),
            Self::Tract(_) => "tract",
        }
    }

    pub(super) fn run(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), AudioError> {
        match self {
            Self::Int8(enhancer) => enhancer.process(input, output),
            Self::Tract(tract) => {
                tract.stft.analyze(input, &mut tract.spectrum);
                tract.model.run(&mut tract.spectrum).map_err(failed)?;
                tract.stft.synthesize(&tract.spectrum, output);
            }
        }
        Ok(())
    }
}

fn failed(err: impl std::fmt::Display) -> AudioError {
    AudioError::Backend(format!("noise suppression model: {err}"))
}
