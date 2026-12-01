use crate::openh264::{OpenH264Decoder, OpenH264Encoder};
use crate::{Backend, Codec, CodecError, DecodeOutput, Decoder, DecoderBackend, Encoder, GpuInput};

mod calibrated;
mod decoder_open;
mod decoders;
mod encoders;

pub use calibrated::Calibrated;
pub use decoders::{DecodeLimits, DecoderSet, StreamHint};
pub use encoders::EncoderSet;

pub fn create_encoder(codec: Codec, backend: Backend) -> Result<Box<dyn Encoder>, CodecError> {
    match (codec, backend) {
        (Codec::H264, Backend::Software) => Ok(Box::new(OpenH264Encoder::new())),
        #[cfg(feature = "ffmpeg")]
        (codec, backend) => Ok(Box::new(crate::ffmpeg::FfmpegEncoder::new(codec, backend)?)),
        #[cfg(not(feature = "ffmpeg"))]
        (_, backend) => Err(CodecError::BackendUnavailable(backend)),
    }
}

pub fn create_decoder(
    codec: Codec,
    backend: DecoderBackend,
) -> Result<Box<dyn Decoder>, CodecError> {
    create_decoder_with(codec, backend, &DecodeOutput::Cpu)
}

pub fn create_decoder_with(
    codec: Codec,
    backend: DecoderBackend,
    output: &DecodeOutput,
) -> Result<Box<dyn Decoder>, CodecError> {
    let _ = output;
    match (codec, backend) {
        (Codec::H264, DecoderBackend::Software) => Ok(Box::new(OpenH264Decoder::new()?)),
        (_, DecoderBackend::MediaCodec) => {
            Err(CodecError::DecoderUnavailable(DecoderBackend::MediaCodec))
        }
        #[cfg(feature = "ffmpeg")]
        (codec, backend) => Ok(Box::new(crate::ffmpeg::FfmpegDecoder::with_output(
            codec,
            backend,
            output.clone(),
        )?)),
        #[cfg(not(feature = "ffmpeg"))]
        (_, backend) => Err(CodecError::DecoderUnavailable(backend)),
    }
}

pub fn gpu_input_for(backend: Backend) -> GpuInput {
    if crate::gpu::zero_copy_disabled() || !backend.is_hardware() {
        return GpuInput::None;
    }
    #[cfg(feature = "ffmpeg")]
    {
        crate::ffmpeg::import::gpu_input_for(backend, None)
    }
    #[cfg(not(feature = "ffmpeg"))]
    {
        GpuInput::None
    }
}
