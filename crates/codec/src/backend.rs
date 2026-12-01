use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Backend {
    VulkanVideo,
    Nvenc,
    Amf,
    Qsv,
    Vaapi,
    Software,
}

impl Backend {
    pub fn encoder_rank(self) -> usize {
        let order: &[Backend] = if cfg!(target_os = "windows") {
            &[
                Backend::Nvenc,
                Backend::Amf,
                Backend::Qsv,
                Backend::VulkanVideo,
                Backend::Vaapi,
                Backend::Software,
            ]
        } else {
            &Backend::ALL
        };
        order.iter().position(|b| *b == self).unwrap_or(order.len())
    }

    pub const ALL: [Backend; 6] = [
        Backend::VulkanVideo,
        Backend::Nvenc,
        Backend::Amf,
        Backend::Qsv,
        Backend::Vaapi,
        Backend::Software,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Backend::VulkanVideo => "vulkan",
            Backend::Nvenc => "nvenc",
            Backend::Amf => "amf",
            Backend::Qsv => "qsv",
            Backend::Vaapi => "vaapi",
            Backend::Software => "software",
        }
    }

    pub fn from_id(id: &str) -> Option<Backend> {
        Backend::ALL
            .into_iter()
            .find(|backend| backend.id().eq_ignore_ascii_case(id))
    }

    pub const fn is_hardware(self) -> bool {
        !matches!(self, Backend::Software)
    }
}

impl fmt::Display for Backend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Backend::VulkanVideo => "Vulkan Video",
            Backend::Nvenc => "NVENC",
            Backend::Amf => "AMF",
            Backend::Qsv => "QSV (oneVPL)",
            Backend::Vaapi => "VA-API",
            Backend::Software => "software",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DecoderBackend {
    MediaCodec,
    Vulkan,
    Nvdec,
    D3D12va,
    D3D11va,
    Vaapi,
    Software,
}

impl DecoderBackend {
    #[cfg(not(feature = "mediacodec"))]
    pub const ALL: [DecoderBackend; 6] = [
        DecoderBackend::Vulkan,
        DecoderBackend::Nvdec,
        DecoderBackend::D3D12va,
        DecoderBackend::D3D11va,
        DecoderBackend::Vaapi,
        DecoderBackend::Software,
    ];

    #[cfg(feature = "mediacodec")]
    pub const ALL: [DecoderBackend; 7] = [
        DecoderBackend::MediaCodec,
        DecoderBackend::Vulkan,
        DecoderBackend::Nvdec,
        DecoderBackend::D3D12va,
        DecoderBackend::D3D11va,
        DecoderBackend::Vaapi,
        DecoderBackend::Software,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            DecoderBackend::MediaCodec => "mediacodec",
            DecoderBackend::Vulkan => "vulkan",
            DecoderBackend::Nvdec => "nvdec",
            DecoderBackend::D3D12va => "d3d12va",
            DecoderBackend::D3D11va => "d3d11va",
            DecoderBackend::Vaapi => "vaapi",
            DecoderBackend::Software => "software",
        }
    }

    pub fn from_id(id: &str) -> Option<DecoderBackend> {
        DecoderBackend::ALL
            .into_iter()
            .find(|backend| backend.id().eq_ignore_ascii_case(id))
    }

    pub const fn is_hardware(self) -> bool {
        !matches!(self, DecoderBackend::Software)
    }
}

impl fmt::Display for DecoderBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DecoderBackend::MediaCodec => "MediaCodec",
            DecoderBackend::Vulkan => "Vulkan Video",
            DecoderBackend::Nvdec => "NVDEC",
            DecoderBackend::D3D12va => "D3D12 Video",
            DecoderBackend::D3D11va => "D3D11 Video",
            DecoderBackend::Vaapi => "VA-API",
            DecoderBackend::Software => "software",
        })
    }
}
