use crate::{Backend, Codec};

pub const CAPPED_MIN_QP: u32 = 20;

pub const CAPPED_MIN_QP_AV1: u32 = 80;

pub const CAPPED_MIN_QP_AV1_GENERIC: u32 = 60;

pub const CAPPED_MIN_QP_AV1_SVT: u32 = 14;

pub const CAPPED_QUALITY: u32 = 20;

pub const PER_FRAME_SETTLE: u32 = 2;

pub const CEILING_TOLERANCE: f64 = 1.1;

pub const LATE_FRAME_SHARE: f64 = 0.1;

pub const MIN_CEILING_TRIM: f64 = 0.25;

pub const CEILING_RECOVER_SECONDS: u32 = 2;

pub const CEILING_RECOVER_ROOM: f64 = 0.5;

pub fn min_qp(codec: Codec, backend: Backend) -> u32 {
    match (codec, backend) {
        (Codec::Av1, Backend::Software) => CAPPED_MIN_QP_AV1_SVT,
        (Codec::Av1, Backend::VulkanVideo | Backend::Vaapi) => CAPPED_MIN_QP_AV1_GENERIC,
        (Codec::Av1, _) => CAPPED_MIN_QP_AV1,
        _ => CAPPED_MIN_QP,
    }
}

pub fn max_qp(codec: Codec) -> u32 {
    if codec == Codec::Av1 { 255 } else { 51 }
}

pub fn supports_capped(backend: Backend) -> bool {
    let _ = backend;
    true
}

pub fn per_frame_ceiling(codec: Codec, backend: Backend) -> bool {
    matches!(
        (backend, codec),
        (Backend::Vaapi, _) | (Backend::VulkanVideo, Codec::Hevc)
    )
}

pub fn qvbr_quality(trim: f64) -> u32 {
    let halvings = (1.0 / trim.clamp(MIN_CEILING_TRIM, 1.0)).log2();
    (f64::from(CAPPED_QUALITY) + 6.0 * halvings)
        .round()
        .min(51.0) as u32
}

pub fn supports_live_bitrate(backend: Backend) -> bool {
    matches!(backend, Backend::Nvenc | Backend::Qsv)
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct CeilingWindow {
    pub(super) bytes: u64,
    pub(super) frames: u32,
    pub(super) late: u32,
    pub(super) largest: usize,
}

pub(super) fn next_trim(trim: f64, fits: u32, window: &CeilingWindow, budget: f64) -> (f64, u32) {
    let allowed = budget * f64::from(window.frames.max(1));
    let spent = window.bytes as f64;
    let late = f64::from(window.late) > LATE_FRAME_SHARE * f64::from(window.frames);
    if spent > allowed * CEILING_TOLERANCE || late {
        let over = (spent / allowed).max(1.0 / 0.9);
        ((trim / over).max(MIN_CEILING_TRIM), 0)
    } else if window.late == 0 && spent < allowed * CEILING_RECOVER_ROOM && trim < 1.0 {
        if fits + 1 < CEILING_RECOVER_SECONDS {
            (trim, fits + 1)
        } else {
            (1.0, 0)
        }
    } else {
        (trim, 0)
    }
}

pub(super) fn trimmed_kbps(requested: u32, trim: f64) -> u32 {
    ((f64::from(requested) * trim).round() as u32).max(1)
}
