use ::openh264::decoder::Decoder as H264Decoder;
use ::openh264::formats::YUVSource;

use super::backend;
use crate::{Codec, CodecError, Decoder, DecoderBackend, EncodedSlice, PixelFormat, RawFrame};

pub struct OpenH264Decoder {
    decoder: H264Decoder,
    bitstream: Vec<u8>,
}

impl OpenH264Decoder {
    pub fn new() -> Result<Self, CodecError> {
        Ok(Self {
            decoder: H264Decoder::new().map_err(backend)?,
            bitstream: Vec::new(),
        })
    }
}

impl Decoder for OpenH264Decoder {
    fn codec(&self) -> Codec {
        Codec::H264
    }

    fn backend(&self) -> DecoderBackend {
        DecoderBackend::Software
    }

    fn decode(&mut self, slices: &[EncodedSlice]) -> Result<Option<RawFrame>, CodecError> {
        let Some(first) = slices.first() else {
            return Ok(None);
        };
        let frame_id = first.frame_id;
        self.bitstream.clear();
        for slice in slices {
            self.bitstream.extend_from_slice(&slice.data);
        }
        let Some(image) = self.decoder.decode(&self.bitstream).map_err(backend)? else {
            return Ok(None);
        };
        let (width, height) = image.dimensions();
        let (y_stride, u_stride, v_stride) = image.strides();
        let (cw, ch) = image.dimensions_uv();
        let mut data = Vec::with_capacity(width * height + 2 * cw * ch);
        for (plane, stride, w, h) in [
            (image.y(), y_stride, width, height),
            (image.u(), u_stride, cw, ch),
            (image.v(), v_stride, cw, ch),
        ] {
            for row in plane.chunks(stride).take(h) {
                let Some(pixels) = row.get(..w) else {
                    return Err(CodecError::Backend(
                        "OpenH264 returned a plane shorter than its size".into(),
                    ));
                };
                data.extend_from_slice(pixels);
            }
        }
        let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
            return Err(CodecError::Backend("image size out of range".into()));
        };
        if data.len() != RawFrame::i420_len(width, height) {
            return Err(CodecError::Backend(
                "OpenH264 returned incomplete planes".into(),
            ));
        }
        Ok(Some(RawFrame::cpu(
            frame_id,
            (width, height),
            PixelFormat::I420,
            width,
            data,
        )))
    }

    fn reset(&mut self) {
        if let Ok(decoder) = H264Decoder::new() {
            self.decoder = decoder;
        }
    }
}
