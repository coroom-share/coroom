use rsmpeg::avutil::AVFrame;
use rsmpeg::error::RsmpegError;

use coroom_proto::video::fit;

use super::super::backend_error;
use super::fill::fill;
use super::{FfmpegEncoder, Submitted, picture_type};
use crate::convert::rgba16f_to_bgra;
use crate::{CodecError, EncoderConfig, PixelFormat, RawFrame};

impl FfmpegEncoder {
    pub(super) fn submit(&mut self, frame: &RawFrame) -> Result<Option<Submitted>, CodecError> {
        let Some(config) = self.config else {
            return Err(not_configured());
        };
        if !frame.width.is_multiple_of(2) || !frame.height.is_multiple_of(2) || frame.width == 0 {
            return Err(CodecError::Unsupported(format!(
                "the codec needs an even size, not {}×{}",
                frame.width, frame.height
            )));
        }
        let (width, height) = fit((frame.width, frame.height), (config.width, config.height));
        let config = EncoderConfig {
            width,
            height,
            ..config
        };
        match frame.gpu.clone() {
            Some(_) if !config.format.is_default() => Err(CodecError::Unsupported(format!(
                "capture GPU images are 4:2:0 SDR only, not {} (the session requests CPU-memory \
                 capture for 4:4:4 and HDR)",
                config.format
            ))),
            Some(image) => self.encode_gpu(frame, &image, config),
            None if frame.format == PixelFormat::Rgba16F && !config.format.is_hdr() => {
                let sdr = rgba16f_to_bgra(frame)?;
                self.encode_cpu(&sdr, config).map(Some)
            }
            None => self.encode_cpu(frame, config).map(Some),
        }
    }

    pub(super) fn ensure_cpu_session(&mut self, config: EncoderConfig) -> Result<(), CodecError> {
        let stale = self.session.as_ref().is_none_or(|s| {
            s.imported.is_some() || (s.width, s.height) != (config.width, config.height)
        });
        if stale {
            self.reopen_as(config, None)?;
        }
        Ok(())
    }

    fn encode_cpu(
        &mut self,
        frame: &RawFrame,
        config: EncoderConfig,
    ) -> Result<Submitted, CodecError> {
        self.ensure_cpu_session(config)?;
        self.last_hw = None;
        let pts = self.next_pts;
        self.next_pts += 1;
        let keyframe = std::mem::take(&mut self.keyframe_requested);
        self.copies = self.send_cpu(frame, pts, keyframe)?;
        Ok(Submitted {
            pts,
            frame_id: frame.frame_id,
            image: None,
            fps: config.fps,
        })
    }

    pub(super) fn send_cpu(
        &mut self,
        frame: &RawFrame,
        pts: i64,
        keyframe: bool,
    ) -> Result<u32, CodecError> {
        let Some(session) = self.session.as_mut() else {
            return Err(no_session());
        };
        let passes = fill(session, frame)?;
        let pict_type = picture_type(keyframe);
        session.sw.set_pts(pts);
        session.sw.set_pict_type(pict_type);
        let (sent, copies) = match session.frames.as_mut() {
            Some(pool) => {
                let mut hw = AVFrame::new();
                pool.get_buffer(&mut hw)
                    .map_err(|err| backend_error("GPU frame", &err))?;
                hw.hwframe_transfer_data(&session.sw)
                    .map_err(|err| backend_error("upload to the GPU", &err))?;
                hw.set_pts(pts);
                hw.set_pict_type(pict_type);
                (session.ctx.send_frame(Some(&hw)), passes + 1)
            }
            None => (session.ctx.send_frame(Some(&session.sw)), passes),
        };
        match sent {
            Ok(()) | Err(RsmpegError::SendFrameAgainError) => Ok(copies),
            Err(err) => Err(backend_error("send the frame", &err)),
        }
    }
}

pub(super) fn not_configured() -> CodecError {
    CodecError::Unsupported("the encoder is not configured".into())
}

pub(super) fn no_session() -> CodecError {
    CodecError::Backend("no encoder session".into())
}
