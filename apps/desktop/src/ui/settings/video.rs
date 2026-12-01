use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QualityPreset {
    MinLatency,
    #[default]
    Balanced,
    MaxQuality,
    Custom,
}

impl QualityPreset {
    pub const PRESETS: [QualityPreset; 3] = [
        QualityPreset::MinLatency,
        QualityPreset::Balanced,
        QualityPreset::MaxQuality,
    ];

    pub fn apply(self, video: &mut Video) {
        match self {
            QualityPreset::MinLatency => {
                video.max_resolution = Resolution::P1080;
                video.fps = 60;
                video.chroma_444 = false;
            }
            QualityPreset::Balanced => {
                video.max_resolution = Resolution::P2160;
                video.fps = 60;
                video.chroma_444 = false;
            }
            QualityPreset::MaxQuality => {
                video.max_resolution = Resolution::P2160;
                video.fps = 120;
                video.chroma_444 = true;
            }
            QualityPreset::Custom => {}
        }
        video.preset = self;
    }

    pub fn matching(video: &Video) -> QualityPreset {
        Self::PRESETS
            .into_iter()
            .find(|preset| {
                let mut probe = video.clone();
                preset.apply(&mut probe);
                probe.max_resolution == video.max_resolution
                    && probe.fps == video.fps
                    && probe.chroma_444 == video.chroma_444
            })
            .unwrap_or(QualityPreset::Custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Live,
    NextRoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoOption {
    Resolution,
    Fps,
    Codec,
    Chroma444,
    Hdr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub codec: CodecChoice,
    pub fps: u32,
    pub max_resolution: Resolution,
    pub chroma_444: bool,
    pub hdr: bool,
    pub encoder: EncoderChoice,
    pub decoder: DecoderChoice,
    pub preset: QualityPreset,
    pub vsync: bool,
}

impl Default for Video {
    fn default() -> Self {
        Self {
            codec: CodecChoice::Auto,
            fps: 60,
            max_resolution: Resolution::P2160,
            chroma_444: false,
            hdr: false,
            encoder: EncoderChoice::Auto,
            decoder: DecoderChoice::Auto,
            preset: QualityPreset::Balanced,
            vsync: false,
        }
    }
}

impl Video {
    pub fn when(option: VideoOption) -> When {
        match option {
            VideoOption::Codec | VideoOption::Resolution | VideoOption::Fps => When::Live,
            VideoOption::Chroma444 | VideoOption::Hdr => When::NextRoom,
        }
    }
}
