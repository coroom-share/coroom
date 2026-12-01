use super::create_decoder_with;
use crate::{
    Capabilities, Codec, CodecError, DecodeOutput, Decoder, DecoderBackend, DecoderSet, StreamHint,
    VideoFormat, decoder_supports,
};

impl DecoderSet {
    fn backend_supports(&self, codec: Codec, backend: DecoderBackend, format: VideoFormat) -> bool {
        #[cfg(feature = "mediacodec")]
        if backend == DecoderBackend::MediaCodec {
            return self
                .android
                .as_ref()
                .is_some_and(|setup| setup.supports(codec, format));
        }
        decoder_supports(codec, backend, format)
    }

    pub fn supports(&self, codec: Codec, format: VideoFormat) -> bool {
        self.available
            .iter()
            .any(|&(c, backend)| c == codec && self.backend_supports(c, backend, format))
    }

    pub fn preferred_supports(&self, codec: Codec, format: VideoFormat) -> bool {
        self.available
            .iter()
            .find(|(c, _)| *c == codec)
            .is_some_and(|&(c, backend)| self.backend_supports(c, backend, format))
    }

    pub fn open(&self, codec: Codec) -> Result<Box<dyn Decoder>, CodecError> {
        self.open_format(codec, VideoFormat::SDR_420)
    }

    pub fn open_format(
        &self,
        codec: Codec,
        format: VideoFormat,
    ) -> Result<Box<dyn Decoder>, CodecError> {
        self.open_stream(codec, format, None)
    }

    pub fn open_stream(
        &self,
        codec: Codec,
        format: VideoFormat,
        hint: Option<StreamHint>,
    ) -> Result<Box<dyn Decoder>, CodecError> {
        let output = match &self.output {
            DecodeOutput::Gpu { vulkan: Some(_) } if !format.is_default() => DecodeOutput::Cpu,
            other => other.clone(),
        };
        let mut last = None;
        for (_, backend) in self
            .available
            .iter()
            .filter(|&&(c, backend)| c == codec && self.backend_supports(c, backend, format))
        {
            match self.create(codec, *backend, (format, &output), hint) {
                Ok(decoder) => return Ok(decoder),
                Err(err) => {
                    if *backend != DecoderBackend::Software {
                        Capabilities::forget_cache();
                    }
                    last = Some(err);
                }
            }
        }
        Err(last.unwrap_or_else(|| {
            CodecError::Unsupported(format!("no {codec} decoder in {format} available"))
        }))
    }

    fn create(
        &self,
        codec: Codec,
        backend: DecoderBackend,
        (format, output): (VideoFormat, &DecodeOutput),
        hint: Option<StreamHint>,
    ) -> Result<Box<dyn Decoder>, CodecError> {
        #[cfg(feature = "mediacodec")]
        if backend == DecoderBackend::MediaCodec {
            return match &self.android {
                Some(setup) => setup.open(codec, format, hint),
                None => Err(CodecError::DecoderUnavailable(backend)),
            };
        }
        let _ = (format, hint);
        create_decoder_with(codec, backend, output)
    }
}
