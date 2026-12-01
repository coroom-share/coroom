use rsmpeg::error::RsmpegError;

use super::super::backend_error;
use super::super::scale::Scaler;
use super::ceiling::zero_bitrate;
use super::rate::{CeilingWindow, trimmed_kbps};
use super::{FfmpegEncoder, Submitted, picture_type};
use crate::{
    Backend, Codec, CodecError, CpuScale, EncodedFrame, EncodedSlice, Encoder, EncoderConfig,
    GpuInput, RawFrame,
};

impl Encoder for FfmpegEncoder {
    fn codec(&self) -> Codec {
        self.codec
    }

    fn backend(&self) -> Backend {
        self.backend
    }

    fn configure(&mut self, config: &EncoderConfig) -> Result<(), CodecError> {
        if config.codec != self.codec {
            return Err(CodecError::Unsupported(format!(
                "this encoder is for {}, not {}",
                self.codec, config.codec
            )));
        }
        if config.width == 0
            || config.height == 0
            || !config.width.is_multiple_of(2)
            || !config.height.is_multiple_of(2)
        {
            return Err(CodecError::Unsupported(format!(
                "the codec needs an even, non-zero size, not {}×{}",
                config.width, config.height
            )));
        }
        if config.fps == 0 || config.bitrate_kbps == 0 {
            return Err(CodecError::Unsupported(
                "fps and bitrate must be greater than zero".into(),
            ));
        }
        self.session = None;
        self.last_hw = None;
        self.session = Some(self.open(config)?);
        self.config = Some(*config);
        self.reopened = 0;
        self.requested_kbps = Some(config.bitrate_kbps);
        self.ceiling_trim = 1.0;
        self.ceiling_fits = 0;
        self.ceiling_window = CeilingWindow::default();
        self.ceiling_pending = None;
        self.ceiling_settle = 0;
        Ok(())
    }

    fn set_bitrate(&mut self, bitrate_kbps: u32) -> Result<(), CodecError> {
        if bitrate_kbps == 0 {
            return Err(zero_bitrate());
        }
        self.requested_kbps = Some(bitrate_kbps);
        self.apply_bitrate(trimmed_kbps(bitrate_kbps, self.ceiling_trim))
    }

    fn repeat_last(&mut self) -> Option<Result<Vec<EncodedSlice>, CodecError>> {
        let (last, frame_id) = self.last_hw.as_ref()?;
        let (mut hw, frame_id) = (last.clone(), *frame_id);
        let fps = self.config?.fps;
        let pts = self.next_pts;
        self.next_pts += 1;
        self.keyframe_requested = false;
        hw.set_pts(pts);
        hw.set_pict_type(picture_type(true));
        let session = self.session.as_mut()?;
        Some(match session.ctx.send_frame(Some(&hw)) {
            Ok(()) | Err(RsmpegError::SendFrameAgainError) => {
                self.copies = 0;
                self.finish_frame(Submitted {
                    pts,
                    frame_id,
                    image: None,
                    fps,
                })
            }
            Err(err) => Err(backend_error("send the repeated frame", &err)),
        })
    }

    fn request_keyframe(&mut self) {
        self.keyframe_requested = true;
    }

    fn encode(&mut self, frame: &RawFrame) -> Result<Vec<EncodedSlice>, CodecError> {
        self.apply_ceiling_trim()?;
        let slices = match self.submit(frame)? {
            Some(submitted) => self.finish_frame(submitted)?,
            None => Vec::new(),
        };
        if !slices.is_empty() {
            let keyframe = slices.iter().any(|slice| slice.keyframe);
            self.watch_ceiling(slices.iter().map(|slice| slice.data.len()).sum(), keyframe);
        }
        Ok(slices)
    }

    fn encode_into(
        &mut self,
        frame: &RawFrame,
        out: &mut Vec<u8>,
    ) -> Result<Option<EncodedFrame>, CodecError> {
        self.apply_ceiling_trim()?;
        let encoded = match self.submit(frame)? {
            Some(submitted) => self.finish_frame_into(submitted, out)?,
            None => {
                out.clear();
                None
            }
        };
        if let Some(encoded) = &encoded {
            self.watch_ceiling(out.len(), encoded.keyframe);
        }
        Ok(encoded)
    }

    fn gpu_input(&self) -> GpuInput {
        if crate::gpu::zero_copy_disabled() {
            GpuInput::None
        } else {
            super::super::import::gpu_input_for(self.backend, self.device.as_ref())
        }
    }

    fn rate_control(&self) -> Option<String> {
        self.rate_control_info().map(ToString::to_string)
    }

    fn cpu_copies(&self) -> u32 {
        self.copies
    }

    fn output_size(&self) -> Option<(u32, u32)> {
        self.session
            .as_ref()
            .filter(|_| self.next_pts > 0)
            .map(|session| (session.width, session.height))
    }

    fn cpu_scale(&self) -> Option<CpuScale> {
        self.session
            .as_ref()
            .and_then(|session| session.scaler.as_ref())
            .and_then(Scaler::last)
    }
}
