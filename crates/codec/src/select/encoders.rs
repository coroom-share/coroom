use std::path::{Path, PathBuf};

use super::{create_encoder, gpu_input_for};
use crate::{
    Backend, Capabilities, Codec, CodecError, Encoder, EncoderConfig, GpuInput, VideoFormat,
    encoder_supports,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderSet {
    pub(super) available: Vec<(Codec, Backend)>,
    pub(super) calibration_cache: Option<PathBuf>,
}

impl EncoderSet {
    pub fn probe() -> Self {
        Self::new(Capabilities::probe().encoders)
    }

    pub fn new(available: impl IntoIterator<Item = (Codec, Backend)>) -> Self {
        let caps = Capabilities::with(available.into_iter().collect(), Vec::new());
        Self {
            available: caps.encoders,
            calibration_cache: None,
        }
    }

    pub fn with_calibration_cache(mut self, path: Option<PathBuf>) -> Self {
        self.calibration_cache = path;
        self
    }

    pub fn calibration_cache(&self) -> Option<&Path> {
        self.calibration_cache.as_deref()
    }

    pub fn openh264() -> Self {
        Self::new([(Codec::H264, Backend::Software)])
    }

    pub fn only_codec(mut self, codec: Option<Codec>) -> Self {
        if let Some(codec) = codec {
            self.available.retain(|(c, _)| *c == codec);
        }
        self
    }

    pub fn only_backend(mut self, backend: Option<Backend>) -> Self {
        if let Some(backend) = backend {
            self.available.retain(|(_, b)| *b == backend);
        }
        self
    }

    pub fn available(&self) -> &[(Codec, Backend)] {
        &self.available
    }

    pub fn is_empty(&self) -> bool {
        self.available.is_empty()
    }

    pub fn codecs(&self) -> Vec<Codec> {
        let mut codecs: Vec<Codec> = self.available.iter().map(|(codec, _)| *codec).collect();
        codecs.dedup();
        codecs
    }

    pub fn gpu_input(&self) -> GpuInput {
        self.available
            .iter()
            .map(|(_, backend)| *backend)
            .find(|backend| backend.is_hardware())
            .map_or(GpuInput::None, gpu_input_for)
    }

    pub fn supports(&self, codec: Codec, format: VideoFormat) -> bool {
        self.available
            .iter()
            .any(|&(c, backend)| c == codec && encoder_supports(c, backend, format))
    }

    pub fn open(&self, config: &EncoderConfig) -> Result<Box<dyn Encoder>, CodecError> {
        let mut last = None;
        for backend in self.candidates(config) {
            match open_one(config, backend) {
                Ok(encoder) => return Ok(encoder),
                Err(err) => {
                    if backend.is_hardware() {
                        Capabilities::forget_cache();
                    }
                    last = Some(err);
                }
            }
        }
        Err(last.unwrap_or_else(|| {
            CodecError::Unsupported(format!(
                "no {} encoder in {} available",
                config.codec, config.format
            ))
        }))
    }

    pub(super) fn candidates(&self, config: &EncoderConfig) -> Vec<Backend> {
        self.available
            .iter()
            .filter(|&&(c, backend)| {
                c == config.codec && encoder_supports(c, backend, config.format)
            })
            .map(|(_, backend)| *backend)
            .collect()
    }
}

pub(super) fn open_one(
    config: &EncoderConfig,
    backend: Backend,
) -> Result<Box<dyn Encoder>, CodecError> {
    let mut encoder = create_encoder(config.codec, backend)?;
    encoder.configure(config)?;
    Ok(encoder)
}
