use crate::{Capabilities, Codec, DecodeOutput, DecoderBackend};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamHint {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DecodeLimits {
    pub max_width: u32,
    pub max_height: u32,
    pub max_fps: u32,
}

#[derive(Debug, Clone)]
pub struct DecoderSet {
    pub(super) available: Vec<(Codec, DecoderBackend)>,
    pub(super) output: DecodeOutput,
    #[cfg(feature = "mediacodec")]
    pub(super) android: Option<std::sync::Arc<crate::mediacodec::AndroidSetup>>,
}

impl PartialEq for DecoderSet {
    fn eq(&self, other: &Self) -> bool {
        self.available == other.available && self.output.is_gpu() == other.output.is_gpu()
    }
}

impl Eq for DecoderSet {}

impl DecoderSet {
    pub fn probe() -> Self {
        Self::new(Capabilities::probe().decoders)
    }

    pub fn new(available: impl IntoIterator<Item = (Codec, DecoderBackend)>) -> Self {
        let caps = Capabilities::with(Vec::new(), available.into_iter().collect());
        Self {
            available: caps.decoders,
            output: DecodeOutput::Cpu,
            #[cfg(feature = "mediacodec")]
            android: None,
        }
    }

    #[cfg(feature = "mediacodec")]
    pub fn android(
        decoders: Vec<crate::mediacodec::AndroidDecoderInfo>,
        surface: crate::mediacodec::SurfaceSlot,
    ) -> Self {
        let setup = crate::mediacodec::AndroidSetup::new(decoders, surface);
        let mut set = Self::new(
            setup
                .codecs()
                .into_iter()
                .map(|codec| (codec, DecoderBackend::MediaCodec)),
        );
        set.output = DecodeOutput::Gpu { vulkan: None };
        set.android = Some(std::sync::Arc::new(setup));
        set
    }

    #[cfg(feature = "mediacodec")]
    pub fn android_setup(&self) -> Option<&crate::mediacodec::AndroidSetup> {
        self.android.as_deref()
    }

    pub fn limits_for(&self, codec: Codec) -> Option<DecodeLimits> {
        #[cfg(feature = "mediacodec")]
        if let Some(setup) = &self.android
            && self
                .available
                .contains(&(codec, DecoderBackend::MediaCodec))
        {
            return setup.limits_for(codec);
        }
        let _ = codec;
        None
    }

    pub fn limits(&self) -> Option<DecodeLimits> {
        #[cfg(feature = "mediacodec")]
        if let Some(setup) = &self.android {
            let codecs: Vec<Codec> = self
                .available
                .iter()
                .filter(|(_, backend)| *backend == DecoderBackend::MediaCodec)
                .map(|(codec, _)| *codec)
                .collect();
            return setup.limits_among(&codecs);
        }
        None
    }

    pub fn with_output(mut self, output: DecodeOutput) -> Self {
        self.output = if crate::gpu::zero_copy_disabled() {
            DecodeOutput::Cpu
        } else {
            output
        };
        self
    }

    pub fn output(&self) -> &DecodeOutput {
        &self.output
    }

    pub fn openh264() -> Self {
        Self::new([(Codec::H264, DecoderBackend::Software)])
    }

    pub fn only_codec(mut self, codec: Option<Codec>) -> Self {
        if let Some(codec) = codec {
            self.available.retain(|(c, _)| *c == codec);
        }
        self
    }

    pub fn only_backend(mut self, backend: Option<DecoderBackend>) -> Self {
        if let Some(backend) = backend {
            self.available.retain(|(_, b)| *b == backend);
        }
        self
    }

    pub fn without(&self, excluded: &[(Codec, DecoderBackend)]) -> Self {
        let mut out = self.clone();
        out.available.retain(|pair| !excluded.contains(pair));
        out
    }

    pub fn available(&self) -> &[(Codec, DecoderBackend)] {
        &self.available
    }

    pub fn is_empty(&self) -> bool {
        self.available.is_empty()
    }
}
