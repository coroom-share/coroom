use rsmpeg::ffi;

use super::backend_options::{self, Options};
use super::rate::supports_capped;
use crate::color::{Chroma, VideoFormat};
use crate::{Backend, Codec, EncoderConfig, RateMode};

pub(super) const LONG_GOP: u32 = 32_767;

pub const SVT_MIN_VBV_MS: u64 = 20;

pub fn vbv_buffer_bits(bitrate_kbps: u32, fps: u32, backend: Backend) -> u64 {
    let frame = u64::from(bitrate_kbps) * 1000 / u64::from(fps.max(1));
    let floor = if backend == Backend::Software {
        u64::from(bitrate_kbps) * SVT_MIN_VBV_MS
    } else {
        0
    };
    frame.max(floor).max(1)
}

pub fn low_latency_options(
    codec: Codec,
    backend: Backend,
    config: &EncoderConfig,
) -> Vec<(&'static str, String)> {
    low_latency_options_with(codec, backend, config, RateMode::Constant)
}

pub fn low_latency_options_with(
    codec: Codec,
    backend: Backend,
    config: &EncoderConfig,
    mode: RateMode,
) -> Vec<(&'static str, String)> {
    let capped = mode == RateMode::Capped && supports_capped(backend);
    let bitrate = u64::from(config.bitrate_kbps) * 1000;
    let fps = config.fps.max(1);
    let mut options: Options = vec![
        ("b", bitrate.to_string()),
        ("maxrate", bitrate.to_string()),
        (
            "bufsize",
            vbv_buffer_bits(config.bitrate_kbps, fps, backend).to_string(),
        ),
        ("bf", "0".into()),
        ("refs", "1".into()),
        ("g", LONG_GOP.to_string()),
    ];
    options.extend(
        color_options(config.format)
            .into_iter()
            .map(|(key, value)| (key, value.to_owned())),
    );
    if let Some(profile) = profile_option(codec, backend, config.format) {
        options.push(("profile", profile.to_owned()));
    }
    if config.slices > 1 && backend != Backend::Software {
        options.push(("slices", config.slices.to_string()));
    }
    backend_options::apply(&mut options, codec, backend, config, capped);
    options
}

pub fn color_options(format: VideoFormat) -> [(&'static str, &'static str); 4] {
    if format.is_hdr() {
        [
            ("color_range", "tv"),
            ("colorspace", "bt2020nc"),
            ("color_primaries", "bt2020"),
            ("color_trc", "smpte2084"),
        ]
    } else {
        [
            ("color_range", "tv"),
            ("colorspace", "bt709"),
            ("color_primaries", "bt709"),
            ("color_trc", "bt709"),
        ]
    }
}

pub fn profile_option(codec: Codec, backend: Backend, format: VideoFormat) -> Option<&'static str> {
    if backend == Backend::Software {
        return None;
    }
    match (format.chroma, format.is_hdr(), codec) {
        (Chroma::Yuv444, _, Codec::H264) => Some("high444p"),
        (Chroma::Yuv444, _, Codec::Hevc) => Some("rext"),
        (Chroma::Yuv444, _, Codec::Av1) => Some("high"),
        (Chroma::Yuv420, true, Codec::Hevc) => Some("main10"),
        _ => None,
    }
}

pub fn software_format(backend: Backend, format: VideoFormat) -> ffi::AVPixelFormat {
    match (backend, format.chroma, format.is_hdr()) {
        (Backend::Software, _, false) => ffi::AV_PIX_FMT_YUV420P,
        (Backend::Software, _, true) => ffi::AV_PIX_FMT_YUV420P10LE,
        (_, Chroma::Yuv420, true) => ffi::AV_PIX_FMT_P010LE,
        (Backend::VulkanVideo, Chroma::Yuv444, _) => ffi::AV_PIX_FMT_NV24,
        (_, Chroma::Yuv444, _) => ffi::AV_PIX_FMT_YUV444P,
        _ => ffi::AV_PIX_FMT_NV12,
    }
}
