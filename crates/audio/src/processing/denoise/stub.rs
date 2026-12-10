use crate::AudioError;
use crate::processing::NoiseQuality;

pub(in crate::processing) enum Denoiser {}

impl Denoiser {
    pub(in crate::processing) fn new(_quality: NoiseQuality) -> Result<Option<Self>, AudioError> {
        Ok(None)
    }

    pub(in crate::processing) fn engine(&self) -> &'static str {
        match *self {}
    }

    pub(in crate::processing) fn process(&mut self, _frame: &mut [f32]) -> Result<(), AudioError> {
        match *self {}
    }
}
