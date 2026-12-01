#![cfg(feature = "ffmpeg")]

use coroom_codec::ffmpeg::encoder::{low_latency_options, software_format, vbv_buffer_bits};
use coroom_codec::{Backend, Codec, EncoderConfig, VideoFormat};
use rsmpeg::ffi;

fn config(codec: Codec) -> EncoderConfig {
    EncoderConfig {
        codec,
        width: 1920,
        height: 1080,
        fps: 60,
        bitrate_kbps: 10_000,
        slices: 4,
        format: VideoFormat::SDR_420,
    }
}

fn get(options: &[(&str, String)], key: &str) -> Option<String> {
    options
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.clone())
}

#[test]
fn the_vbv_buffer_holds_one_frame() {
    assert_eq!(vbv_buffer_bits(10_000, 60, Backend::Nvenc), 166_666);
    assert_eq!(vbv_buffer_bits(10_000, 120, Backend::Vaapi), 83_333);
    assert_eq!(
        vbv_buffer_bits(10_000, 0, Backend::Nvenc),
        10_000_000,
        "without fps, one second"
    );
    assert_eq!(vbv_buffer_bits(0, 60, Backend::Nvenc), 1);
    assert_eq!(vbv_buffer_bits(10_000, 60, Backend::Software), 200_000);
    assert_eq!(vbv_buffer_bits(10_000, 30, Backend::Software), 333_333);
    for codec in Codec::PREFERENCE {
        for backend in Backend::ALL {
            let options = low_latency_options(codec, backend, &config(codec));
            let expected = if backend == Backend::Software {
                "200000"
            } else {
                "166666"
            };
            assert_eq!(
                get(&options, "bufsize").as_deref(),
                Some(expected),
                "{codec:?} {backend:?}"
            );
        }
    }
}

#[test]
fn colour_is_signalled_in_bt709_or_bt2020_pq() {
    let sdr = low_latency_options(Codec::Hevc, Backend::Nvenc, &config(Codec::Hevc));
    assert_eq!(get(&sdr, "colorspace").as_deref(), Some("bt709"));
    assert_eq!(get(&sdr, "color_primaries").as_deref(), Some("bt709"));
    assert_eq!(get(&sdr, "color_trc").as_deref(), Some("bt709"));
    assert_eq!(get(&sdr, "color_range").as_deref(), Some("tv"));
    assert_eq!(get(&sdr, "profile"), None);
    let hdr_config = EncoderConfig {
        format: VideoFormat::HDR10_420,
        ..config(Codec::Hevc)
    };
    let hdr = low_latency_options(Codec::Hevc, Backend::Nvenc, &hdr_config);
    assert_eq!(get(&hdr, "colorspace").as_deref(), Some("bt2020nc"));
    assert_eq!(get(&hdr, "color_trc").as_deref(), Some("smpte2084"));
    assert_eq!(get(&hdr, "profile").as_deref(), Some("main10"));
    let full = EncoderConfig {
        format: VideoFormat::SDR_444,
        ..config(Codec::H264)
    };
    let nvenc = low_latency_options(Codec::H264, Backend::Nvenc, &full);
    assert_eq!(get(&nvenc, "profile").as_deref(), Some("high444p"));
    assert_eq!(
        software_format(Backend::Nvenc, VideoFormat::SDR_444),
        ffi::AV_PIX_FMT_YUV444P
    );
    assert_eq!(
        software_format(Backend::VulkanVideo, VideoFormat::SDR_444),
        ffi::AV_PIX_FMT_NV24
    );
    assert_eq!(
        software_format(Backend::Software, VideoFormat::HDR10_420),
        ffi::AV_PIX_FMT_YUV420P10LE
    );
    assert_eq!(
        software_format(Backend::Qsv, VideoFormat::HDR10_420),
        ffi::AV_PIX_FMT_P010LE
    );
    let svt = low_latency_options(Codec::Av1, Backend::Software, &hdr_config);
    assert_eq!(
        get(&svt, "profile"),
        None,
        "SVT-AV1 derives it from the format"
    );
}

#[test]
fn options_follow_the_contract() {
    let nvenc = low_latency_options(Codec::Hevc, Backend::Nvenc, &config(Codec::Hevc));
    assert_eq!(get(&nvenc, "preset").as_deref(), Some("p1"));
    assert_eq!(get(&nvenc, "tune").as_deref(), Some("ull"));
    assert_eq!(get(&nvenc, "forced-idr").as_deref(), Some("1"));
    assert_eq!(get(&nvenc, "bf").as_deref(), Some("0"));
    assert_eq!(get(&nvenc, "slices").as_deref(), Some("4"));
    let svt = low_latency_options(Codec::Av1, Backend::Software, &config(Codec::Av1));
    assert_eq!(get(&svt, "preset").as_deref(), Some("12"));
    assert!(get(&svt, "svtav1-params").is_some_and(|p| p.contains("pred-struct=1")));
    assert_eq!(get(&svt, "b"), get(&svt, "maxrate"), "CBR");
    let amf = low_latency_options(Codec::Av1, Backend::Amf, &config(Codec::Av1));
    assert_eq!(get(&amf, "usage").as_deref(), Some("ultralowlatency"));
    assert_eq!(get(&amf, "latency").as_deref(), Some("lowest_latency"));
    let qsv = low_latency_options(Codec::H264, Backend::Qsv, &config(Codec::H264));
    assert_eq!(get(&qsv, "low_delay_brc").as_deref(), Some("1"));
    let vaapi = low_latency_options(Codec::H264, Backend::Vaapi, &config(Codec::H264));
    assert_eq!(get(&vaapi, "rc_mode").as_deref(), Some("CBR"));
}

#[test]
fn software_av1_does_not_ask_for_slices() {
    let svt = low_latency_options(Codec::Av1, Backend::Software, &config(Codec::Av1));
    assert!(svt.iter().all(|(key, _)| *key != "slices"));
    let vaapi = low_latency_options(Codec::Hevc, Backend::Vaapi, &config(Codec::Hevc));
    assert!(
        vaapi
            .iter()
            .any(|(key, value)| *key == "slices" && value == "4")
    );
}
