use std::fmt;
use std::time::Duration;

use crate::{Backend, Codec, CodecError, DecoderBackend, GpuInput, RawFrame, VideoFormat};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RateMode {
    Constant,
    #[default]
    Capped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderConfig {
    pub codec: Codec,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub slices: u8,
    pub format: VideoFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodedFrame {
    pub frame_id: u64,
    pub keyframe: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedSlice {
    pub frame_id: u64,
    pub index: u8,
    pub count: u8,
    pub keyframe: bool,
    pub data: Vec<u8>,
}

pub trait Encoder: Send {
    fn codec(&self) -> Codec;

    fn backend(&self) -> Backend;

    fn configure(&mut self, config: &EncoderConfig) -> Result<(), CodecError>;

    fn set_bitrate(&mut self, bitrate_kbps: u32) -> Result<(), CodecError>;

    fn live_bitrate(&self) -> bool {
        false
    }

    fn request_keyframe(&mut self);

    fn repeat_last(&mut self) -> Option<Result<Vec<EncodedSlice>, CodecError>> {
        None
    }

    fn encode(&mut self, frame: &RawFrame) -> Result<Vec<EncodedSlice>, CodecError>;

    fn encode_into(
        &mut self,
        frame: &RawFrame,
        out: &mut Vec<u8>,
    ) -> Result<Option<EncodedFrame>, CodecError> {
        out.clear();
        let slices = self.encode(frame)?;
        let Some(first) = slices.first() else {
            return Ok(None);
        };
        let encoded = EncodedFrame {
            frame_id: first.frame_id,
            keyframe: slices.iter().any(|slice| slice.keyframe),
        };
        for slice in &slices {
            out.extend_from_slice(&slice.data);
        }
        Ok(Some(encoded))
    }

    fn gpu_input(&self) -> GpuInput {
        GpuInput::None
    }

    fn cpu_copies(&self) -> u32 {
        1
    }

    fn rate_control(&self) -> Option<String> {
        None
    }

    fn output_size(&self) -> Option<(u32, u32)> {
        None
    }

    fn cpu_scale(&self) -> Option<CpuScale> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuScale {
    pub from: (u32, u32),
    pub to: (u32, u32),
    pub took: Duration,
}

impl fmt::Display for CpuScale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}×{} → {}×{} in {:.2} ms",
            self.from.0,
            self.from.1,
            self.to.0,
            self.to.1,
            self.took.as_secs_f64() * 1000.0
        )
    }
}

pub trait Decoder: Send {
    fn codec(&self) -> Codec;

    fn backend(&self) -> DecoderBackend;

    fn decode(&mut self, slices: &[EncodedSlice]) -> Result<Option<RawFrame>, CodecError>;

    fn reset(&mut self);

    fn cpu_copies(&self) -> u32 {
        1
    }
}
