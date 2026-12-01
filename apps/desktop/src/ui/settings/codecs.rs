use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CodecChoice {
    #[default]
    Auto,
    Av1,
    Hevc,
    H264,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EncoderChoice {
    #[default]
    Auto,
    Nvenc,
    Amf,
    Qsv,
    Vulkan,
    Vaapi,
    Software,
}

impl EncoderChoice {
    pub fn backend(self) -> Option<coroom_session::codec::Backend> {
        use coroom_session::codec::Backend;
        match self {
            EncoderChoice::Auto => None,
            EncoderChoice::Nvenc => Some(Backend::Nvenc),
            EncoderChoice::Amf => Some(Backend::Amf),
            EncoderChoice::Qsv => Some(Backend::Qsv),
            EncoderChoice::Vulkan => Some(Backend::VulkanVideo),
            EncoderChoice::Vaapi => Some(Backend::Vaapi),
            EncoderChoice::Software => Some(Backend::Software),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DecoderChoice {
    #[default]
    Auto,
    Software,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Resolution {
    P720,
    #[default]
    P1080,
    P1440,
    P2160,
}

impl Resolution {
    pub const ALL: [Resolution; 4] = [
        Resolution::P720,
        Resolution::P1080,
        Resolution::P1440,
        Resolution::P2160,
    ];

    pub const fn size(self) -> (u32, u32) {
        match self {
            Resolution::P720 => (1280, 720),
            Resolution::P1080 => (1920, 1080),
            Resolution::P1440 => (2560, 1440),
            Resolution::P2160 => (3840, 2160),
        }
    }
}
