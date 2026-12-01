#[cfg(target_os = "android")]
mod android;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod decoder;
pub mod info;
pub mod surface;

pub use decoder::{OUTPUT_WAIT_LIMIT, PIPELINE_EVIDENCE};
pub use info::{AndroidChoice, AndroidDecoderInfo, codec_from_mime, mime};
pub use surface::{OutputSurface, PresentOutcome, SurfaceFrame, SurfaceSlot};

use crate::{Codec, CodecError, DecodeLimits, Decoder, DecoderBackend, StreamHint, VideoFormat};

#[derive(Debug, Clone)]
pub struct AndroidSetup {
    choices: Vec<AndroidChoice>,
    slot: SurfaceSlot,
}

impl AndroidSetup {
    pub fn new(decoders: Vec<AndroidDecoderInfo>, slot: SurfaceSlot) -> Self {
        Self {
            choices: info::choose(decoders),
            slot,
        }
    }

    pub fn choices(&self) -> &[AndroidChoice] {
        &self.choices
    }

    pub fn slot(&self) -> &SurfaceSlot {
        &self.slot
    }

    pub fn codecs(&self) -> Vec<Codec> {
        self.choices.iter().map(|choice| choice.codec).collect()
    }

    fn choice(&self, codec: Codec) -> Option<&AndroidChoice> {
        self.choices.iter().find(|choice| choice.codec == codec)
    }

    pub fn supports(&self, codec: Codec, format: VideoFormat) -> bool {
        self.choice(codec)
            .is_some_and(|choice| choice.supports(format))
    }

    pub fn limits_for(&self, codec: Codec) -> Option<DecodeLimits> {
        self.choice(codec).map(AndroidChoice::limits)
    }

    pub fn limits_among(&self, codecs: &[Codec]) -> Option<DecodeLimits> {
        codecs
            .iter()
            .filter_map(|&codec| self.limits_for(codec))
            .reduce(|a, b| DecodeLimits {
                max_width: a.max_width.min(b.max_width),
                max_height: a.max_height.min(b.max_height),
                max_fps: a.max_fps.min(b.max_fps),
            })
    }

    pub fn open(
        &self,
        codec: Codec,
        format: VideoFormat,
        hint: Option<StreamHint>,
    ) -> Result<Box<dyn Decoder>, CodecError> {
        let Some(choice) = self.choice(codec) else {
            return Err(CodecError::DecoderUnavailable(DecoderBackend::MediaCodec));
        };
        let mut last = None;
        for info in choice
            .components
            .iter()
            .filter(|info| info.supports(format))
        {
            match open_component(codec, info, hint, &self.slot) {
                Ok(decoder) => return Ok(decoder),
                Err(err) => last = Some(err),
            }
        }
        Err(last.unwrap_or_else(|| {
            CodecError::Unsupported(format!(
                "no MediaCodec decoder for {codec} supports {format}"
            ))
        }))
    }
}

#[cfg(target_os = "android")]
fn open_component(
    codec: Codec,
    info: &AndroidDecoderInfo,
    hint: Option<StreamHint>,
    slot: &SurfaceSlot,
) -> Result<Box<dyn Decoder>, CodecError> {
    android::open(codec, info.clone(), hint, slot)
}

#[cfg(not(target_os = "android"))]
fn open_component(
    _codec: Codec,
    _info: &AndroidDecoderInfo,
    _hint: Option<StreamHint>,
    _slot: &SurfaceSlot,
) -> Result<Box<dyn Decoder>, CodecError> {
    Err(CodecError::DecoderUnavailable(DecoderBackend::MediaCodec))
}
