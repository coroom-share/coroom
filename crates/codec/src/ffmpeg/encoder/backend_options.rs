use super::options::vbv_buffer_bits;
use super::rate::{CAPPED_QUALITY, max_qp, min_qp};
use crate::{Backend, Codec, EncoderConfig};

pub(super) type Options = Vec<(&'static str, String)>;

fn set(options: &mut Options, key: &'static str, value: impl Into<String>) {
    let value = value.into();
    match options.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => options.push((key, value)),
    }
}

pub(super) fn apply(
    options: &mut Options,
    codec: Codec,
    backend: Backend,
    config: &EncoderConfig,
    capped: bool,
) {
    match backend {
        Backend::Software => software(options, codec, config, capped),
        Backend::Nvenc => nvenc(options, codec, capped),
        Backend::Amf => amf(options, codec, capped),
        Backend::Qsv => qsv(options, codec, config, capped),
        Backend::Vaapi => vaapi(options, config, capped),
        Backend::VulkanVideo => vulkan(options, codec, config, capped),
    }
}

fn software(options: &mut Options, codec: Codec, config: &EncoderConfig, capped: bool) {
    let pixels = u64::from(config.width) * u64::from(config.height);
    set(
        options,
        "preset",
        if pixels <= 1280 * 720 { "11" } else { "12" },
    );
    let params = "pred-struct=1:rc=2:rtc=1:lookahead=0:scd=0";
    let params = if capped {
        format!("{params}:min-qp={}", min_qp(codec, Backend::Software))
    } else {
        params.into()
    };
    set(options, "svtav1-params", params);
}

fn nvenc(options: &mut Options, codec: Codec, capped: bool) {
    set(options, "preset", "p1");
    set(options, "tune", "ull");
    if capped {
        set(options, "rc", "vbr");
        set(options, "qmin", min_qp(codec, Backend::Nvenc).to_string());
        set(options, "qmax", max_qp(codec).to_string());
    } else {
        set(options, "rc", "cbr");
    }
    for (key, value) in [
        ("zerolatency", "1"),
        ("delay", "0"),
        ("rc-lookahead", "0"),
        ("forced-idr", "1"),
        ("intra-refresh", "0"),
        ("no-scenecut", "1"),
    ] {
        set(options, key, value);
    }
}

fn amf(options: &mut Options, codec: Codec, capped: bool) {
    set(options, "usage", "ultralowlatency");
    set(options, "rc", "cbr");
    if capped {
        let (min, max) = (
            min_qp(codec, Backend::Amf).to_string(),
            max_qp(codec).to_string(),
        );
        set(options, "filler_data", "0");
        if codec == Codec::H264 {
            set(options, "qmin", min);
            set(options, "qmax", max);
        } else {
            set(options, "min_qp_i", min.clone());
            set(options, "min_qp_p", min);
            set(options, "max_qp_i", max.clone());
            set(options, "max_qp_p", max);
        }
    }
    let latency = if codec == Codec::Av1 {
        "lowest_latency"
    } else {
        "1"
    };
    set(options, "latency", latency);
    set(options, "preencode", "0");
    set(options, "async_depth", "1");
    set(options, "forced_idr", "1");
    if codec == Codec::H264 {
        set(options, "intra_refresh_mb", "0");
    }
}

fn qsv(options: &mut Options, codec: Codec, config: &EncoderConfig, capped: bool) {
    set(options, "preset", "veryfast");
    set(options, "async_depth", "1");
    set(options, "low_delay_brc", "1");
    set(options, "forced_idr", "1");
    if capped && codec == Codec::Av1 {
        set(
            options,
            "b",
            (u64::from(config.bitrate_kbps) * 500).to_string(),
        );
    } else if capped {
        let min = min_qp(codec, Backend::Qsv).to_string();
        set(options, "strict", "-1");
        set(options, "min_qp_i", min.clone());
        set(options, "min_qp_p", min);
    }
    if codec != Codec::Av1 {
        set(options, "scenario", "remotegaming");
        set(options, "int_ref_type", "none");
    }
}

fn vaapi(options: &mut Options, config: &EncoderConfig, capped: bool) {
    if capped {
        let frame_bits = vbv_buffer_bits(config.bitrate_kbps, config.fps.max(1), Backend::Vaapi);
        set(options, "rc_mode", "QVBR");
        set(options, "global_quality", CAPPED_QUALITY.to_string());
        set(
            options,
            "max_frame_size",
            frame_bits.div_ceil(8).to_string(),
        );
    } else {
        set(options, "rc_mode", "CBR");
    }
    set(options, "async_depth", "1");
}

fn vulkan(options: &mut Options, codec: Codec, config: &EncoderConfig, capped: bool) {
    set(options, "rc_mode", "cbr");
    if capped && codec == Codec::Hevc {
        set(options, "rc_mode", "vbr");
        set(
            options,
            "b",
            (u64::from(config.bitrate_kbps) * 500).to_string(),
        );
    } else if capped {
        set(
            options,
            "qmin",
            min_qp(codec, Backend::VulkanVideo).to_string(),
        );
        if codec != Codec::Av1 {
            set(options, "qmax", max_qp(codec).to_string());
        }
    }
    set(options, "tune", "ull");
    set(options, "usage", "stream");
    set(options, "content", "rendered");
    set(options, "async_depth", "1");
}
