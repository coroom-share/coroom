use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum HostCodecArg {
    #[value(help = "The best one shared with the guests.")]
    Auto,
    #[value(help = "AV1.")]
    Av1,
    #[value(help = "HEVC.")]
    Hevc,
    #[value(help = "H.264.")]
    H264,
}

impl HostCodecArg {
    pub(crate) fn codec(self) -> Option<Codec> {
        match self {
            HostCodecArg::Auto => None,
            HostCodecArg::Av1 => Some(Codec::Av1),
            HostCodecArg::Hevc => Some(Codec::Hevc),
            HostCodecArg::H264 => Some(Codec::H264),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CodecArg {
    #[value(help = "H.264.")]
    H264,
    #[value(help = "HEVC.")]
    Hevc,
    #[value(help = "AV1.")]
    Av1,
}

impl CodecArg {
    pub(crate) fn codec(self) -> Codec {
        match self {
            CodecArg::H264 => Codec::H264,
            CodecArg::Hevc => Codec::Hevc,
            CodecArg::Av1 => Codec::Av1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum EncoderArg {
    #[value(help = "The best one that works.")]
    Auto,
    #[value(help = "SVT-AV1 or OpenH264.")]
    Software,
    #[value(help = "Vulkan Video.")]
    Vulkan,
    #[value(help = "NVIDIA NVENC.")]
    Nvenc,
    #[value(help = "AMD AMF.")]
    Amf,
    #[value(help = "Intel QSV.")]
    Qsv,
    #[value(help = "VA-API.")]
    Vaapi,
}

impl EncoderArg {
    pub(crate) fn backend(self) -> Option<Backend> {
        match self {
            EncoderArg::Auto => None,
            EncoderArg::Software => Some(Backend::Software),
            EncoderArg::Vulkan => Some(Backend::VulkanVideo),
            EncoderArg::Nvenc => Some(Backend::Nvenc),
            EncoderArg::Amf => Some(Backend::Amf),
            EncoderArg::Qsv => Some(Backend::Qsv),
            EncoderArg::Vaapi => Some(Backend::Vaapi),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum DecoderArg {
    #[value(help = "The best one that works.")]
    Auto,
    #[value(help = "dav1d, OpenH264 or FFmpeg's `hevc`.")]
    Software,
    #[value(help = "Vulkan Video.")]
    Vulkan,
    #[value(help = "NVIDIA NVDEC.")]
    Nvdec,
    #[value(help = "Direct3D 12 Video.")]
    D3d12va,
    #[value(help = "Direct3D 11 Video.")]
    D3d11va,
    #[value(help = "VA-API.")]
    Vaapi,
}

impl DecoderArg {
    pub(crate) fn backend(self) -> Option<DecoderBackend> {
        match self {
            DecoderArg::Auto => None,
            DecoderArg::Software => Some(DecoderBackend::Software),
            DecoderArg::Vulkan => Some(DecoderBackend::Vulkan),
            DecoderArg::Nvdec => Some(DecoderBackend::Nvdec),
            DecoderArg::D3d12va => Some(DecoderBackend::D3D12va),
            DecoderArg::D3d11va => Some(DecoderBackend::D3D11va),
            DecoderArg::Vaapi => Some(DecoderBackend::Vaapi),
        }
    }
}
