use std::collections::VecDeque;

use rsmpeg::avcodec::AVCodec;

use super::super::import::ImportMode;
use super::super::{create_device, encoder_device, encoder_name};
use super::rate::{CeilingWindow, supports_capped};
use super::{FfmpegEncoder, RateControl};
use crate::{Backend, Codec, CodecError, RateMode};

impl FfmpegEncoder {
    pub fn new(codec: Codec, backend: Backend) -> Result<Self, CodecError> {
        super::super::init_logging();
        let av_codec = encoder_name(codec, backend)
            .and_then(AVCodec::find_encoder_by_name)
            .ok_or(CodecError::BackendUnavailable(backend))?;
        let device = match encoder_device(backend) {
            Some(device) => {
                Some(create_device(device).map_err(|_| CodecError::BackendUnavailable(backend))?)
            }
            None => None,
        };
        Ok(Self {
            codec,
            backend,
            av_codec,
            device,
            session: None,
            config: None,
            keyframe_requested: false,
            next_pts: 0,
            in_flight: VecDeque::new(),
            unused_options: Vec::new(),
            reopened: 0,
            orphan_packets: 0,
            last_hw: None,
            importer: None,
            rate_mode: RateMode::default(),
            capped_refused: false,
            ceiling_window: CeilingWindow::default(),
            ceiling_trim: 1.0,
            ceiling_fits: 0,
            requested_kbps: None,
            ceiling_pending: None,
            ceiling_settle: 0,
            zero_copy_failed: false,
            gpu_note: None,
            copies: 0,
        })
    }

    pub fn set_rate_mode(&mut self, mode: RateMode) {
        self.rate_mode = mode;
        self.capped_refused = false;
        self.ceiling_trim = 1.0;
        self.ceiling_fits = 0;
        self.ceiling_window = CeilingWindow::default();
    }

    pub(super) fn capped(&self) -> bool {
        self.rate_mode == RateMode::Capped && supports_capped(self.backend) && !self.capped_refused
    }

    pub fn gpu_note(&self) -> Option<&str> {
        self.gpu_note.as_deref()
    }

    pub fn zero_copy(&self) -> bool {
        self.importer
            .as_ref()
            .is_some_and(|importer| importer.mode() == ImportMode::Zero)
    }

    pub fn unused_options(&self) -> &[String] {
        &self.unused_options
    }

    pub fn reopened(&self) -> u64 {
        self.reopened
    }

    pub fn orphan_packets(&self) -> u64 {
        self.orphan_packets
    }

    pub fn rate_control_info(&self) -> Option<&RateControl> {
        self.session.as_ref().map(|session| &session.rate_control)
    }

    pub fn requested_kbps(&self) -> Option<u32> {
        self.requested_kbps
    }

    pub fn ceiling_trim(&self) -> f64 {
        self.ceiling_trim
    }
}

impl Drop for FfmpegEncoder {
    fn drop(&mut self) {
        if let Some(session) = self.session.as_mut()
            && session.ctx.send_frame(None).is_ok()
        {
            for _ in 0..64 {
                if session.ctx.receive_packet().is_err() {
                    break;
                }
            }
        }
    }
}
