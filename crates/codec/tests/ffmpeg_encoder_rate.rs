#![cfg(feature = "ffmpeg")]

use coroom_codec::ffmpeg::FfmpegEncoder;
use coroom_codec::ffmpeg::encoder::{
    CAPPED_QUALITY, MIN_CEILING_TRIM, low_latency_options_with, per_frame_ceiling, qvbr_quality,
    supports_live_bitrate,
};
use coroom_codec::{Backend, Codec, CodecError, Encoder, EncoderConfig, RateMode, VideoFormat};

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

#[test]
fn no_hardware_encoder_spends_a_constant_rate_by_default() {
    for codec in Codec::PREFERENCE {
        for backend in Backend::ALL {
            if backend == Backend::Software {
                continue;
            }
            let options =
                low_latency_options_with(codec, backend, &config(codec), RateMode::default());
            let value = |key: &str| {
                options
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.to_ascii_lowercase())
            };
            let mode = value("rc").or_else(|| value("rc_mode"));
            let floor = ["qmin", "min_qp_i", "min_qp_p"]
                .iter()
                .any(|key| value(key).is_some());
            let variable = match backend {
                Backend::Qsv => value("b") != value("maxrate"),
                _ => matches!(mode.as_deref(), Some("vbr" | "qvbr")),
            };
            assert!(
                variable || floor,
                "{codec:?}/{backend:?} at a constant rate without a floor: {options:?}"
            );
            if mode.as_deref() == Some("cbr") || backend == Backend::Qsv && !variable {
                let no_filler = match backend {
                    Backend::Amf => value("filler_data").as_deref() == Some("0"),
                    Backend::Qsv => value("strict").as_deref() == Some("-1"),
                    _ => true,
                };
                assert!(no_filler, "{codec:?}/{backend:?} with filler: {options:?}");
            }
        }
    }
}

#[test]
fn qvbr_quality_follows_the_trim() {
    assert_eq!(qvbr_quality(1.0), CAPPED_QUALITY);
    assert_eq!(qvbr_quality(0.5), CAPPED_QUALITY + 6);
    assert_eq!(qvbr_quality(MIN_CEILING_TRIM), CAPPED_QUALITY + 12);
    assert_eq!(
        qvbr_quality(0.01),
        CAPPED_QUALITY + 12,
        "does not go below MIN_CEILING_TRIM"
    );
    assert!(per_frame_ceiling(Codec::Hevc, Backend::Vaapi));
    assert!(per_frame_ceiling(Codec::Hevc, Backend::VulkanVideo));
    assert!(!per_frame_ceiling(Codec::Av1, Backend::VulkanVideo));
    assert!(!per_frame_ceiling(Codec::Av1, Backend::Nvenc));
}

#[test]
fn no_backend_changes_bitrate_live() {
    assert!(supports_live_bitrate(Backend::Nvenc) && supports_live_bitrate(Backend::Qsv));
    for codec in Codec::PREFERENCE {
        for backend in Backend::ALL {
            if let Ok(encoder) = FfmpegEncoder::new(codec, backend) {
                assert!(!encoder.live_bitrate(), "{codec:?}/{backend:?}");
            }
        }
    }
}

#[test]
fn unavailable_backends_are_reported() {
    assert_eq!(
        FfmpegEncoder::new(Codec::Hevc, Backend::Software).err(),
        Some(CodecError::BackendUnavailable(Backend::Software))
    );
}
