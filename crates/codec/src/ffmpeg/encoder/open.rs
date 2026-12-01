use rsmpeg::avcodec::AVCodecContext;
use rsmpeg::avutil::{AVFrame, AVHWFramesContext};

use super::super::scale::tag_color;
use super::super::{backend_error, encoder_device, hw_pixel_format, log_warning, open_codec};
use super::options::{low_latency_options_with, software_format};
use super::rate::qvbr_quality;
use super::rate_control::read_rate_control;
use super::{FfmpegEncoder, Session, c_dim};
use crate::{Backend, CodecError, EncoderConfig, RateMode};
use rsmpeg::ffi;

impl FfmpegEncoder {
    pub(super) fn open(&mut self, config: &EncoderConfig) -> Result<Session, CodecError> {
        self.open_with(config, None)
    }

    pub(super) fn open_with(
        &mut self,
        config: &EncoderConfig,
        imported: Option<AVHWFramesContext>,
    ) -> Result<Session, CodecError> {
        if self.capped() {
            match self.open_mode(config, imported.clone(), RateMode::Capped) {
                Ok(session) => return Ok(session),
                Err(err) => {
                    log_warning(&format!(
                        "{} does not open with a ceiling ({err}); staying at a constant rate",
                        self.av_codec.name().to_string_lossy()
                    ));
                    self.capped_refused = true;
                }
            }
        }
        self.open_mode(config, imported, RateMode::Constant)
    }

    fn attach_frames(
        &self,
        ctx: &mut AVCodecContext,
        config: &EncoderConfig,
        imported: Option<AVHWFramesContext>,
    ) -> Result<Option<AVHWFramesContext>, CodecError> {
        let hw_frames = matches!(
            self.backend,
            Backend::VulkanVideo | Backend::Nvenc | Backend::Vaapi
        );
        let sw_format = software_format(self.backend, config.format);
        match (&self.device, encoder_device(self.backend), imported) {
            (_, _, Some(mut imported)) => {
                let format = imported.data().format;
                ctx.set_pix_fmt(format);
                ctx.set_hw_frames_ctx(imported);
            }
            (Some(device), Some(device_type), None) if hw_frames => {
                let mut pool = device.hwframe_ctx_alloc();
                {
                    let data = pool.data();
                    data.format = hw_pixel_format(device_type);
                    data.sw_format = sw_format;
                    data.width = c_dim(config.width);
                    data.height = c_dim(config.height);
                    data.initial_pool_size = if self.backend == Backend::Vaapi { 8 } else { 0 };
                }
                pool.init()
                    .map_err(|err| backend_error("GPU frames for the encoder", &err))?;
                ctx.set_pix_fmt(hw_pixel_format(device_type));
                ctx.set_hw_frames_ctx(pool.clone());
                return Ok(Some(pool));
            }
            (Some(device), _, None) => {
                ctx.set_pix_fmt(sw_format);
                ctx.set_hw_device_ctx(device.clone());
            }
            (None, _, None) => ctx.set_pix_fmt(sw_format),
        }
        Ok(None)
    }

    fn open_mode(
        &mut self,
        config: &EncoderConfig,
        imported: Option<AVHWFramesContext>,
        mode: RateMode,
    ) -> Result<Session, CodecError> {
        let mut ctx = AVCodecContext::new(&self.av_codec);
        let (width, height) = (config.width, config.height);
        let fps = c_dim(config.fps.max(1));
        ctx.set_width(c_dim(width));
        ctx.set_height(c_dim(height));
        ctx.set_time_base(ffi::AVRational { num: 1, den: fps });
        ctx.set_framerate(ffi::AVRational { num: fps, den: 1 });
        ctx.set_max_b_frames(0);
        let sw_format = software_format(self.backend, config.format);
        let imported_key = imported
            .as_ref()
            .map(|frames| super::super::vulkan::buffer_key(frames.as_ptr()));
        let frames = self.attach_frames(&mut ctx, config, imported)?;
        let mut options = low_latency_options_with(self.codec, self.backend, config, mode);
        if mode == RateMode::Capped && self.backend == Backend::Vaapi {
            let quality = qvbr_quality(self.ceiling_trim).to_string();
            if let Some(entry) = options.iter_mut().find(|(key, _)| *key == "global_quality") {
                entry.1 = quality;
            }
        }
        self.unused_options = open_codec(&mut ctx, &options).map_err(|err| {
            CodecError::Unsupported(format!(
                "{} does not open {}×{} at {} fps: {}",
                self.av_codec.name().to_string_lossy(),
                width,
                height,
                config.fps,
                super::super::describe(&err)
            ))
        })?;
        let rate_control = read_rate_control(&ctx, &options, &self.unused_options);
        if rate_control.bit_rate <= 0 && !(mode == RateMode::Capped && self.backend == Backend::Qsv)
        {
            log_warning(&format!(
                "{} opened without a bitrate ({rate_control}); unrecognised options: {:?}",
                self.av_codec.name().to_string_lossy(),
                self.unused_options
            ));
        }
        let mut sw = AVFrame::new();
        sw.set_format(sw_format);
        sw.set_width(c_dim(width));
        sw.set_height(c_dim(height));
        sw.alloc_buffer()
            .map_err(|err| backend_error("frame buffer", &err))?;
        tag_color(&mut sw, config.format.is_hdr(), false);
        self.in_flight.clear();
        self.next_pts = 0;
        Ok(Session {
            ctx,
            frames,
            sw,
            sw_format,
            width,
            height,
            hdr: config.format.is_hdr(),
            imported: imported_key,
            rate_control,
            scaler: None,
            converted: None,
        })
    }

    pub(super) fn reopen(&mut self, config: EncoderConfig) -> Result<(), CodecError> {
        let (imported, config) = match &self.session {
            Some(session) => {
                let imported = match &self.importer {
                    Some(importer) if session.imported.is_some() => importer.encoder_frames(),
                    _ => None,
                };
                let open = EncoderConfig {
                    width: session.width,
                    height: session.height,
                    ..config
                };
                (imported, open)
            }
            None => (None, config),
        };
        self.reopen_as(config, imported)
    }

    pub(super) fn reopen_as(
        &mut self,
        config: EncoderConfig,
        imported: Option<AVHWFramesContext>,
    ) -> Result<(), CodecError> {
        self.session = None;
        self.last_hw = None;
        let session = self.open_with(&config, imported)?;
        self.session = Some(session);
        let (width, height) = self
            .config
            .map_or((config.width, config.height), |cap| (cap.width, cap.height));
        self.config = Some(EncoderConfig {
            width,
            height,
            ..config
        });
        self.reopened += 1;
        Ok(())
    }
}
