use std::fmt;

use crate::{Backend, DecoderBackend};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
}

impl Codec {
    pub const PREFERENCE: [Codec; 3] = [Codec::Av1, Codec::Hevc, Codec::H264];

    pub const fn id(self) -> &'static str {
        match self {
            Codec::H264 => "h264",
            Codec::Hevc => "hevc",
            Codec::Av1 => "av1",
        }
    }

    pub fn from_id(id: &str) -> Option<Codec> {
        Codec::PREFERENCE
            .into_iter()
            .find(|codec| codec.id().eq_ignore_ascii_case(id))
    }
}

impl fmt::Display for Codec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Codec::H264 => "H.264",
            Codec::Hevc => "HEVC",
            Codec::Av1 => "AV1",
        })
    }
}

pub fn encoder_label(codec: Codec, backend: Backend) -> String {
    match (codec, backend) {
        (Codec::Av1, Backend::Software) => "SVT-AV1".to_owned(),
        (Codec::H264, Backend::Software) => "OpenH264".to_owned(),
        (Codec::Hevc, Backend::Software) => "no software encoder".to_owned(),
        (_, backend) => backend.to_string(),
    }
}

pub fn decoder_label(codec: Codec, backend: DecoderBackend) -> String {
    match (codec, backend) {
        (Codec::Av1, DecoderBackend::Software) => "dav1d".to_owned(),
        (Codec::H264, DecoderBackend::Software) => "OpenH264".to_owned(),
        (Codec::Hevc, DecoderBackend::Software) => "FFmpeg hevc".to_owned(),
        (_, backend) => backend.to_string(),
    }
}
