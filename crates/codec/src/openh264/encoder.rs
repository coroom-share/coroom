use ::openh264::encoder::{Encoder as H264Encoder, FrameType};

use super::{backend, build, contains_idr, i420_view};
use crate::{
    Backend, Codec, CodecError, EncodedSlice, Encoder, EncoderConfig, PixelFormat, RawFrame,
};

pub struct OpenH264Encoder {
    config: Option<EncoderConfig>,
    encoder: Option<H264Encoder>,
    keyframe_requested: bool,
    scratch: Vec<u8>,
    output: Vec<u8>,
    output_size: Option<(u32, u32)>,
    #[cfg(feature = "ffmpeg")]
    reducer: Option<crate::ffmpeg::scale::I420Reducer>,
    #[cfg(feature = "ffmpeg")]
    last_scale: Option<crate::CpuScale>,
}

impl Default for OpenH264Encoder {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenH264Encoder {
    pub fn new() -> Self {
        Self {
            config: None,
            encoder: None,
            keyframe_requested: false,
            scratch: Vec::new(),
            output: Vec::new(),
            output_size: None,
            #[cfg(feature = "ffmpeg")]
            reducer: None,
            #[cfg(feature = "ffmpeg")]
            last_scale: None,
        }
    }
}

fn not_configured() -> CodecError {
    CodecError::Unsupported("the encoder is not configured".into())
}

fn validate(config: &EncoderConfig) -> Result<(), CodecError> {
    let (width, height) = (config.width, config.height);
    let problem = if config.codec != Codec::H264 {
        format!("OpenH264 only encodes H.264, not {:?}", config.codec)
    } else if width == 0 || height == 0 || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
        format!("OpenH264 needs an even, non-zero size, not {width}×{height}")
    } else if width.max(height) > 3840 || width.min(height) > 2160 {
        format!("OpenH264 supports up to 3840×2160, not {width}×{height}")
    } else if config.fps == 0 || config.bitrate_kbps == 0 {
        "fps and bitrate must be greater than zero".to_owned()
    } else if !config.format.is_default() {
        format!(
            "OpenH264 only encodes 8-bit 4:2:0 SDR, not {}",
            config.format
        )
    } else {
        return Ok(());
    };
    Err(CodecError::Unsupported(problem))
}

impl Encoder for OpenH264Encoder {
    fn codec(&self) -> Codec {
        Codec::H264
    }

    fn output_size(&self) -> Option<(u32, u32)> {
        self.output_size
    }

    #[cfg(feature = "ffmpeg")]
    fn cpu_scale(&self) -> Option<crate::CpuScale> {
        self.last_scale
    }

    fn backend(&self) -> Backend {
        Backend::Software
    }

    fn configure(&mut self, config: &EncoderConfig) -> Result<(), CodecError> {
        validate(config)?;
        self.encoder = Some(build(config)?);
        self.config = Some(*config);
        Ok(())
    }

    fn set_bitrate(&mut self, bitrate_kbps: u32) -> Result<(), CodecError> {
        let Some(mut config) = self.config else {
            return Err(not_configured());
        };
        if bitrate_kbps == 0 {
            return Err(CodecError::Unsupported(
                "the bitrate must be greater than zero".into(),
            ));
        }
        if config.bitrate_kbps == bitrate_kbps {
            return Ok(());
        }
        config.bitrate_kbps = bitrate_kbps;
        self.encoder = Some(build(&config)?);
        self.config = Some(config);
        Ok(())
    }

    fn request_keyframe(&mut self) {
        self.keyframe_requested = true;
    }

    fn encode(&mut self, frame: &RawFrame) -> Result<Vec<EncodedSlice>, CodecError> {
        let (Some(encoder), Some(config)) = (self.encoder.as_mut(), self.config) else {
            return Err(not_configured());
        };
        if !frame.width.is_multiple_of(2) || !frame.height.is_multiple_of(2) {
            return Err(CodecError::Unsupported(format!(
                "OpenH264 needs an even size, not {}×{}",
                frame.width, frame.height
            )));
        }
        if !matches!(frame.format, PixelFormat::Bgra | PixelFormat::I420) {
            return Err(CodecError::Unsupported(format!(
                "OpenH264 does not accept {:?}; deliver BGRA or I420 in CPU memory",
                frame.format
            )));
        }
        #[allow(unused_mut)]
        let mut size = (frame.width, frame.height);
        #[cfg(feature = "ffmpeg")]
        let reduced = {
            let wanted = coroom_proto::video::fit(size, (config.width, config.height));
            if wanted != size {
                let reducer = match self.reducer.as_mut() {
                    Some(reducer) => reducer,
                    None => self
                        .reducer
                        .insert(crate::ffmpeg::scale::I420Reducer::new()?),
                };
                let planes = reducer.reduce(frame, wanted)?;
                size = wanted;
                self.last_scale = Some(planes.scale);
                Some(planes)
            } else {
                self.last_scale = None;
                None
            }
        };
        let _ = config;
        let (cw, ch) = RawFrame::chroma_size(size.0, size.1);
        let (cw, ch) = (cw as usize, ch as usize);
        #[cfg(feature = "ffmpeg")]
        let view = if let Some(planes) = &reduced {
            super::I420View {
                width: size.0 as usize,
                height: size.1 as usize,
                y_stride: planes.y_stride,
                chroma_stride: planes.chroma_stride,
                y: planes.y,
                u: planes.u,
                v: planes.v,
            }
        } else {
            i420_view(frame, &mut self.scratch, (cw, ch))?
        };
        #[cfg(not(feature = "ffmpeg"))]
        let view = i420_view(frame, &mut self.scratch, (cw, ch))?;
        self.output_size = Some(size);

        if std::mem::take(&mut self.keyframe_requested) {
            encoder.force_intra_frame();
        }
        let bitstream = encoder.encode(&view).map_err(backend)?;
        if matches!(bitstream.frame_type(), FrameType::Skip | FrameType::Invalid) {
            return Ok(Vec::new());
        }
        self.output.clear();
        bitstream.write_vec(&mut self.output);
        if self.output.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![EncodedSlice {
            frame_id: frame.frame_id,
            index: 0,
            count: 1,
            keyframe: contains_idr(&self.output),
            data: self.output.clone(),
        }])
    }
}
