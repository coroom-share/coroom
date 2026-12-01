use rsmpeg::avcodec::AVCodec;
use rsmpeg::ffi;

use super::super::options::LONG_GOP;
use super::super::{low_latency_options, low_latency_options_with, software_format};
use super::{config, option_exists};
use crate::color::VideoFormat;
use crate::ffmpeg::encoder_name;
use crate::{Backend, Codec, RateMode};

#[test]
fn low_latency_options_exist() {
    let mut checked = Vec::new();
    for codec in Codec::PREFERENCE {
        for backend in Backend::ALL {
            let Some(av_codec) =
                encoder_name(codec, backend).and_then(AVCodec::find_encoder_by_name)
            else {
                continue;
            };
            for mode in [RateMode::Constant, RateMode::Capped] {
                for (key, _) in low_latency_options_with(codec, backend, &config(codec), mode) {
                    assert!(
                        option_exists(&av_codec, key),
                        "{} has no `{key}` option ({mode:?})",
                        av_codec.name().to_string_lossy()
                    );
                }
            }
            checked.push(av_codec.name().to_string_lossy().into_owned());
        }
    }
    eprintln!("options checked on: {checked:?}");
    assert!(
        checked.iter().any(|name| name == "libsvtav1"),
        "{checked:?}"
    );
}

#[test]
fn encoder_pixel_formats_back_the_table() {
    let mut checked = Vec::new();
    for codec in Codec::PREFERENCE {
        for backend in Backend::ALL {
            let Some(av_codec) =
                encoder_name(codec, backend).and_then(AVCodec::find_encoder_by_name)
            else {
                continue;
            };
            let Some(formats) = av_codec.pix_fmts() else {
                continue;
            };
            let hw_only = formats.iter().all(|f| {
                [
                    ffi::AV_PIX_FMT_VAAPI,
                    ffi::AV_PIX_FMT_VULKAN,
                    ffi::AV_PIX_FMT_QSV,
                    ffi::AV_PIX_FMT_CUDA,
                ]
                .contains(f)
            });
            if hw_only {
                continue;
            }
            for format in [VideoFormat::SDR_444, VideoFormat::HDR10_420] {
                if crate::encoder_supports(codec, backend, format) {
                    let wanted = software_format(backend, format);
                    assert!(
                        formats.contains(&wanted),
                        "{} does not accept {wanted} for {format}",
                        av_codec.name().to_string_lossy()
                    );
                }
            }
            checked.push(av_codec.name().to_string_lossy().into_owned());
        }
    }
    eprintln!("formats checked on: {checked:?}");
    assert!(checked.iter().any(|name| name == "libsvtav1"));
}

#[test]
fn no_encoder_refreshes_on_its_own() {
    const NAMES: [&str; 4] = [
        "intra-refresh",
        "intra_refresh_mb",
        "int_ref_type",
        "intra_refresh",
    ];
    let mut checked = Vec::new();
    for codec in Codec::PREFERENCE {
        for backend in Backend::ALL {
            let Some(av_codec) =
                encoder_name(codec, backend).and_then(AVCodec::find_encoder_by_name)
            else {
                continue;
            };
            let name = av_codec.name().to_string_lossy().into_owned();
            let options = low_latency_options(codec, backend, &config(codec));
            let get = |key: &str| {
                options
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.as_str())
            };
            for option in NAMES {
                if option_exists(&av_codec, option) {
                    assert!(
                        matches!(get(option), Some("0" | "none")),
                        "{name}: `{option}` is not requested off ({:?})",
                        get(option)
                    );
                }
            }
            assert_eq!(get("g"), Some(LONG_GOP.to_string().as_str()), "{name}: GOP");
            let forced = if backend == Backend::Software {
                "svtav1-params"
            } else {
                "forced_idr"
            };
            if backend != Backend::Vaapi && backend != Backend::VulkanVideo {
                assert!(
                    options.iter().any(|(key, _)| key.starts_with(&forced[..4])),
                    "{name}: no forced intra"
                );
            }
            checked.push(name);
        }
    }
    eprintln!("no intra-refresh checked on: {checked:?}");
    for (codec, backend) in [
        (Codec::Hevc, Backend::Nvenc),
        (Codec::H264, Backend::Amf),
        (Codec::Hevc, Backend::Qsv),
    ] {
        let options = low_latency_options(codec, backend, &config(codec));
        assert!(
            options
                .iter()
                .any(|(key, value)| NAMES.contains(key) && matches!(value.as_str(), "0" | "none")),
            "{codec:?}/{backend:?}: intra-refresh off even when this build lacks it"
        );
    }
}
