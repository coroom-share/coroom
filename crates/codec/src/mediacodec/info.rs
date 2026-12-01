mod params;

use serde::{Deserialize, Serialize};

use crate::color::Chroma;
use crate::{Codec, DecodeLimits, DecoderBackend, VideoFormat, decoder_supports};

pub use params::{
    FormatParams, KEY_CROP_BOTTOM, KEY_CROP_LEFT, KEY_CROP_RIGHT, KEY_CROP_TOP, KEY_HEIGHT,
    KEY_LOW_LATENCY, KEY_MAX_HEIGHT, KEY_MAX_INPUT_SIZE, KEY_MAX_WIDTH, KEY_MIME,
    KEY_OPERATING_RATE, KEY_PRIORITY, KEY_WIDTH, ParamValue, format_params, grown_input_size,
};

pub const MIME_H264: &str = "video/avc";
pub const MIME_HEVC: &str = "video/hevc";
pub const MIME_AV1: &str = "video/av01";

pub const fn mime(codec: Codec) -> &'static str {
    match codec {
        Codec::H264 => MIME_H264,
        Codec::Hevc => MIME_HEVC,
        Codec::Av1 => MIME_AV1,
    }
}

pub fn codec_from_mime(mime: &str) -> Option<Codec> {
    Codec::PREFERENCE
        .into_iter()
        .find(|&codec| self::mime(codec).eq_ignore_ascii_case(mime.trim()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AndroidDecoderInfo {
    pub name: String,
    pub mime: String,
    pub hardware: bool,
    #[serde(default)]
    pub secure_required: bool,
    #[serde(default)]
    pub low_latency: bool,
    #[serde(default)]
    pub adaptive_playback: bool,
    pub max_width: u32,
    pub max_height: u32,
    pub max_fps: u32,
    #[serde(default)]
    pub achievable_fps: Option<f64>,
    #[serde(default)]
    pub main10: bool,
    #[serde(default)]
    pub yuv444: bool,
}

impl AndroidDecoderInfo {
    pub fn codec(&self) -> Option<Codec> {
        codec_from_mime(&self.mime)
    }

    pub fn fps_at_max(&self) -> u32 {
        match self.achievable_fps {
            Some(measured) if measured.is_finite() && measured >= 1.0 => {
                let measured = measured.min(f64::from(u32::MAX)) as u32;
                self.max_fps.min(measured)
            }
            _ => self.max_fps,
        }
    }

    pub fn limits(&self) -> DecodeLimits {
        DecodeLimits {
            max_width: self.max_width,
            max_height: self.max_height,
            max_fps: self.fps_at_max(),
        }
    }

    pub fn supports(&self, format: VideoFormat) -> bool {
        let Some(codec) = self.codec() else {
            return false;
        };
        if !decoder_supports(codec, DecoderBackend::MediaCodec, format) {
            return false;
        }
        if format.is_default() {
            return true;
        }
        match format.chroma {
            Chroma::Yuv444 => self.yuv444,
            Chroma::Yuv420 => self.main10,
        }
    }

    fn usable(&self) -> bool {
        self.hardware
            && !self.secure_required
            && self.codec().is_some()
            && !self.name.trim().is_empty()
            && !self.name.contains('\0')
            && self.max_width >= 2
            && self.max_height >= 2
            && self.fps_at_max() >= 1
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AndroidChoice {
    pub codec: Codec,
    pub components: Vec<AndroidDecoderInfo>,
}

impl AndroidChoice {
    pub fn limits(&self) -> DecodeLimits {
        self.components
            .first()
            .map_or(DecodeLimits::default(), AndroidDecoderInfo::limits)
    }

    pub fn supports(&self, format: VideoFormat) -> bool {
        self.components.iter().any(|info| info.supports(format))
    }
}

pub fn choose(decoders: Vec<AndroidDecoderInfo>) -> Vec<AndroidChoice> {
    let mut seen: Vec<String> = Vec::new();
    let mut usable: Vec<AndroidDecoderInfo> = Vec::new();
    for info in decoders {
        if !info.usable() || seen.contains(&info.name) {
            continue;
        }
        seen.push(info.name.clone());
        usable.push(info);
    }
    Codec::PREFERENCE
        .into_iter()
        .filter_map(|codec| {
            let mut components: Vec<AndroidDecoderInfo> = usable
                .iter()
                .filter(|info| info.codec() == Some(codec))
                .cloned()
                .collect();
            components.sort_by_key(|info| !info.low_latency);
            (!components.is_empty()).then_some(AndroidChoice { codec, components })
        })
        .collect()
}
