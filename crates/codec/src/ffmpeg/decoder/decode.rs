use rsmpeg::error::RsmpegError;
use rsmpeg::ffi;

use super::FfmpegDecoder;
use super::buffer::packet_from;
use crate::ffmpeg::backend_error;
use crate::{Codec, CodecError, Decoder, DecoderBackend, EncodedSlice, RawFrame};

impl Decoder for FfmpegDecoder {
    fn codec(&self) -> Codec {
        self.codec
    }

    fn backend(&self) -> DecoderBackend {
        self.backend
    }

    fn decode(&mut self, slices: &[EncodedSlice]) -> Result<Option<RawFrame>, CodecError> {
        let Some(first) = slices.first() else {
            return Ok(None);
        };
        let frame_id = first.frame_id;
        let pts = i64::try_from(frame_id).unwrap_or(i64::MAX);
        let packet = packet_from(slices, pts)?;
        let mut latest = None;
        let mut pending = true;
        for _ in 0..2 {
            match self.ctx.send_packet(Some(&packet)) {
                Ok(()) => pending = false,
                Err(RsmpegError::DecoderFullError) => {}
                Err(RsmpegError::SendPacketError(code)) if code == ffi::AVERROR_INVALIDDATA => {
                    return Err(CodecError::MissingReference);
                }
                Err(err) => return Err(backend_error("sending the packet", &err)),
            }
            loop {
                match self.ctx.receive_frame() {
                    Ok(frame) => latest = Some(frame),
                    Err(RsmpegError::DecoderDrainError | RsmpegError::DecoderFlushedError) => {
                        break;
                    }
                    Err(err) => return Err(backend_error("receiving the frame", &err)),
                }
            }
            if !pending {
                break;
            }
        }
        if pending {
            return Err(CodecError::MissingReference);
        }
        match latest {
            Some(frame) => {
                let id = u64::try_from(frame.pts).unwrap_or(frame_id);
                self.output_frame(frame, id).map(Some)
            }
            None => Ok(None),
        }
    }

    fn reset(&mut self) {
        self.ctx.flush_buffers();
        if let Ok(ctx) = Self::open(
            &self.av_codec,
            self.codec,
            self.backend,
            self.device.as_ref(),
            self.output.is_gpu(),
        ) {
            self.ctx = ctx;
        }
    }

    fn cpu_copies(&self) -> u32 {
        self.copies
    }
}
