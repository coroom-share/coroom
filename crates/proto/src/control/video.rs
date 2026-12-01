use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DecoderBackend {
    Vulkan,
    Nvdec,
    D3D12va,
    D3D11va,
    Vaapi,
    Software,
    MediaCodec,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    pub decoders: Vec<(Codec, DecoderBackend)>,
    pub max_width: u32,
    pub max_height: u32,
    pub max_fps: u32,
    pub yuv444: Vec<Codec>,
    pub hdr10: Vec<Codec>,
    pub can_host: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorMatrix {
    Bt709,
    Bt2020,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorRange {
    Limited,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorTransfer {
    Sdr,
    Pq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ColorSpace {
    pub matrix: ColorMatrix,
    pub range: ColorRange,
    pub transfer: ColorTransfer,
}

impl ColorSpace {
    pub const SDR: ColorSpace = ColorSpace {
        matrix: ColorMatrix::Bt709,
        range: ColorRange::Limited,
        transfer: ColorTransfer::Sdr,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Chroma {
    Yuv420,
    Yuv444,
}
