mod backend;
pub mod calibrate;
pub mod caps;
mod codecs;
pub mod color;
pub mod convert;
mod error;
#[cfg(feature = "ffmpeg")]
pub mod ffmpeg;
mod frame;
pub mod gpu;
#[cfg(feature = "mediacodec")]
pub mod mediacodec;
pub mod openh264;
pub mod picture;
pub mod pool;
pub mod select;
pub mod slices;
mod traits;

pub use backend::{Backend, DecoderBackend};
pub use calibrate::{CalibrationCache, CalibrationKey, CalibrationResult, calibrate};
pub use caps::{Capabilities, decoder_supports, encoder_supports};
pub use codecs::{Codec, decoder_label, encoder_label};
pub use color::{Chroma, ColorSpace, VideoFormat};
pub use error::CodecError;
pub use frame::{PixelFormat, RawFrame};
pub use gpu::{DecodeOutput, GpuImage, GpuInput};
pub use pool::BufferPool;
pub use select::{DecodeLimits, DecoderSet, EncoderSet, StreamHint};
pub use traits::{CpuScale, Decoder, EncodedFrame, EncodedSlice, Encoder, EncoderConfig, RateMode};

pub const DEFAULT_SLICES: u8 = 4;
