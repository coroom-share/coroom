use coroom_codec::{Chroma, Codec, DecoderBackend, DecoderSet, VideoFormat};
use coroom_transport::proto::control::{Capabilities as WireCapabilities, ControlMessage};

use super::convert::{codec_from_wire, codec_to_wire, decoder_from_wire, decoder_to_wire};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestCapabilities {
    pub decoders: Vec<(Codec, DecoderBackend)>,
    pub max_width: u32,
    pub max_height: u32,
    pub max_fps: u32,
    pub yuv444: Vec<Codec>,
    pub hdr10: Vec<Codec>,
    pub can_host: bool,
}

impl GuestCapabilities {
    pub const MAX: (u32, u32, u32) = (3840, 2160, 240);

    pub fn new(decoders: Vec<(Codec, DecoderBackend)>) -> Self {
        let (max_width, max_height, max_fps) = Self::MAX;
        Self {
            decoders,
            max_width,
            max_height,
            max_fps,
            yuv444: Vec::new(),
            hdr10: Vec::new(),
            can_host: true,
        }
    }

    pub fn from_decoders(set: &DecoderSet, yuv444: bool, hdr10: bool) -> Self {
        let mut codecs: Vec<Codec> = set.available().iter().map(|(codec, _)| *codec).collect();
        codecs.dedup();
        let supporting = |format: VideoFormat| -> Vec<Codec> {
            codecs
                .iter()
                .copied()
                .filter(|&codec| set.preferred_supports(codec, format))
                .collect()
        };
        let mut caps = Self::new(set.available().to_vec());
        if yuv444 {
            caps.yuv444 = supporting(VideoFormat::SDR_444);
        }
        if hdr10 {
            caps.hdr10 = supporting(VideoFormat::HDR10_420);
        }
        caps
    }

    pub fn accepts(&self, codec: Codec, format: VideoFormat) -> bool {
        if format.is_default() {
            true
        } else if format.is_hdr() {
            format.chroma == Chroma::Yuv420 && self.hdr10.contains(&codec)
        } else {
            self.yuv444.contains(&codec)
        }
    }

    pub fn h264_fallback() -> Self {
        Self {
            can_host: false,
            ..Self::new(vec![(Codec::H264, DecoderBackend::Software)])
        }
    }

    pub fn to_message(&self) -> ControlMessage {
        ControlMessage::Capabilities(WireCapabilities {
            decoders: self
                .decoders
                .iter()
                .map(|&(codec, backend)| (codec_to_wire(codec), decoder_to_wire(backend)))
                .collect(),
            max_width: self.max_width,
            max_height: self.max_height,
            max_fps: self.max_fps,
            yuv444: self.yuv444.iter().copied().map(codec_to_wire).collect(),
            hdr10: self.hdr10.iter().copied().map(codec_to_wire).collect(),
            can_host: self.can_host,
        })
    }

    pub fn from_wire(caps: &WireCapabilities) -> Self {
        Self {
            decoders: caps
                .decoders
                .iter()
                .map(|&(codec, backend)| (codec_from_wire(codec), decoder_from_wire(backend)))
                .collect(),
            max_width: caps.max_width,
            max_height: caps.max_height,
            max_fps: caps.max_fps,
            yuv444: caps.yuv444.iter().copied().map(codec_from_wire).collect(),
            hdr10: caps.hdr10.iter().copied().map(codec_from_wire).collect(),
            can_host: caps.can_host,
        }
    }
}
