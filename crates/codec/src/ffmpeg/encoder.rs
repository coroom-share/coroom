mod backend_options;
mod ceiling;
mod convert;
mod drain;
mod encoder_impl;
mod fill;
mod gpu_path;
mod lifecycle;
mod open;
mod options;
mod rate;
mod rate_control;
mod submit;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::fmt;

use rsmpeg::avcodec::{AVCodecContext, AVCodecRef};
use rsmpeg::avutil::{AVFrame, AVHWDeviceContext, AVHWFramesContext};
use rsmpeg::ffi;

pub use options::{
    SVT_MIN_VBV_MS, color_options, low_latency_options, low_latency_options_with, profile_option,
    software_format, vbv_buffer_bits,
};
pub use rate::{
    CAPPED_MIN_QP, CAPPED_MIN_QP_AV1, CAPPED_MIN_QP_AV1_GENERIC, CAPPED_MIN_QP_AV1_SVT,
    CAPPED_QUALITY, CEILING_RECOVER_ROOM, CEILING_RECOVER_SECONDS, CEILING_TOLERANCE,
    LATE_FRAME_SHARE, MIN_CEILING_TRIM, PER_FRAME_SETTLE, max_qp, min_qp, per_frame_ceiling,
    qvbr_quality, supports_capped, supports_live_bitrate,
};
pub use rate_control::RateControl;

use super::import::GpuImporter;
use super::scale::Scaler;
use crate::gpu::GpuImage;
use crate::{Backend, Codec, EncoderConfig, RateMode};
use rate::CeilingWindow;

struct Session {
    ctx: AVCodecContext,
    frames: Option<AVHWFramesContext>,
    sw: AVFrame,
    sw_format: ffi::AVPixelFormat,
    width: u32,
    height: u32,
    hdr: bool,
    imported: Option<usize>,
    rate_control: RateControl,
    scaler: Option<Scaler>,
    converted: Option<AVFrame>,
}

pub struct FfmpegEncoder {
    codec: Codec,
    backend: Backend,
    av_codec: AVCodecRef<'static>,
    device: Option<AVHWDeviceContext>,
    session: Option<Session>,
    config: Option<EncoderConfig>,
    keyframe_requested: bool,
    next_pts: i64,
    in_flight: VecDeque<(i64, u64, Option<GpuImage>)>,
    unused_options: Vec<String>,
    reopened: u64,
    orphan_packets: u64,
    last_hw: Option<(AVFrame, u64)>,
    importer: Option<GpuImporter>,
    rate_mode: RateMode,
    capped_refused: bool,
    ceiling_window: CeilingWindow,
    ceiling_trim: f64,
    ceiling_fits: u32,
    requested_kbps: Option<u32>,
    ceiling_pending: Option<u32>,
    ceiling_settle: u32,
    zero_copy_failed: bool,
    gpu_note: Option<String>,
    copies: u32,
}

impl fmt::Debug for FfmpegEncoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FfmpegEncoder")
            .field("codec", &self.codec)
            .field("backend", &self.backend)
            .field("config", &self.config)
            .field("importer", &self.importer)
            .finish_non_exhaustive()
    }
}

struct Submitted {
    pts: i64,
    frame_id: u64,
    image: Option<GpuImage>,
    fps: u32,
}

fn picture_type(keyframe: bool) -> ffi::AVPictureType {
    if keyframe {
        ffi::AV_PICTURE_TYPE_I
    } else {
        ffi::AV_PICTURE_TYPE_NONE
    }
}

fn c_dim(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
