use super::super::log_warning;
use super::FfmpegEncoder;
use super::options::vbv_buffer_bits;
use super::rate::{
    CEILING_TOLERANCE, MIN_CEILING_TRIM, PER_FRAME_SETTLE, next_trim, per_frame_ceiling,
    supports_live_bitrate, trimmed_kbps,
};
use super::submit::not_configured;
use crate::CodecError;

pub(super) fn zero_bitrate() -> CodecError {
    CodecError::Unsupported("the bitrate must be greater than zero".into())
}

impl FfmpegEncoder {
    pub(super) fn apply_bitrate(&mut self, bitrate_kbps: u32) -> Result<(), CodecError> {
        let Some(mut config) = self.config else {
            return Err(not_configured());
        };
        if bitrate_kbps == 0 {
            return Err(zero_bitrate());
        }
        if config.bitrate_kbps == bitrate_kbps {
            return Ok(());
        }
        config.bitrate_kbps = bitrate_kbps;
        if supports_live_bitrate(self.backend)
            && let Some(session) = self.session.as_mut()
        {
            let bitrate = i64::from(bitrate_kbps) * 1000;
            let vbv = i32::try_from(vbv_buffer_bits(bitrate_kbps, config.fps, self.backend))
                .unwrap_or(i32::MAX);
            session.ctx.set_bit_rate(bitrate);
            unsafe {
                let ctx = session.ctx.as_mut_ptr();
                (*ctx).rc_max_rate = bitrate;
                (*ctx).rc_buffer_size = vbv;
            }
            self.config = Some(config);
            return Ok(());
        }
        self.reopen(config)
    }

    pub(super) fn watch_ceiling(&mut self, bytes: usize, keyframe: bool) {
        let Some(config) = self.config.filter(|_| self.capped()) else {
            return;
        };
        let requested = self.requested_kbps.unwrap_or(config.bitrate_kbps);
        let fps = config.fps.max(1);
        let budget = f64::from(requested) * 1000.0 / 8.0 / f64::from(fps);
        let over_budget = bytes as f64 > budget * CEILING_TOLERANCE;
        let per_frame = per_frame_ceiling(self.codec, self.backend);
        if per_frame {
            self.ceiling_settle = self.ceiling_settle.saturating_sub(1);
            if !keyframe && self.ceiling_settle == 0 && over_budget {
                let over = (bytes as f64 / budget).max(1.0 / 0.9);
                let trim = (self.ceiling_trim / over).max(MIN_CEILING_TRIM);
                if trim < self.ceiling_trim {
                    self.ceiling_trim = trim;
                    self.ceiling_fits = 0;
                    self.ceiling_settle = PER_FRAME_SETTLE + 1;
                    self.ceiling_pending = Some(trimmed_kbps(requested, trim));
                }
            }
        }
        let window = &mut self.ceiling_window;
        window.bytes += bytes as u64;
        window.frames += 1;
        window.largest = window.largest.max(bytes);
        if !keyframe && over_budget {
            window.late += 1;
        }
        if window.frames < fps {
            return;
        }
        let window = std::mem::take(&mut self.ceiling_window);
        let before = self.ceiling_trim;
        let (trim, fits) = next_trim(self.ceiling_trim, self.ceiling_fits, &window, budget);
        if trim >= before || !per_frame {
            (self.ceiling_trim, self.ceiling_fits) = (trim, fits);
        }
        if (self.ceiling_trim - before).abs() <= f64::EPSILON {
            return;
        }
        let trimmed = trimmed_kbps(requested, self.ceiling_trim);
        if self.ceiling_trim < before {
            log_warning(&format!(
                "{} exceeds the {requested} kbit/s ceiling ({:.0} kbit/s, largest frame {} KB); \
                 asking for {trimmed}",
                self.av_codec.name().to_string_lossy(),
                window.bytes as f64 * 8.0 / 1000.0 * f64::from(fps) / f64::from(window.frames),
                window.largest / 1000
            ));
        }
        self.ceiling_pending = Some(trimmed);
    }

    pub(super) fn apply_ceiling_trim(&mut self) -> Result<(), CodecError> {
        match self.ceiling_pending.take() {
            Some(kbps) => self.apply_bitrate(kbps),
            None => Ok(()),
        }
    }
}
