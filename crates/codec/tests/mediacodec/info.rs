use coroom_codec::mediacodec::info::{
    FormatParams, KEY_CROP_BOTTOM, KEY_CROP_LEFT, KEY_CROP_RIGHT, KEY_CROP_TOP, KEY_LOW_LATENCY,
    KEY_MAX_HEIGHT, KEY_MAX_INPUT_SIZE, KEY_MAX_WIDTH, KEY_MIME, KEY_OPERATING_RATE, KEY_PRIORITY,
    KEY_WIDTH, MIME_AV1, MIME_H264, MIME_HEVC, ParamValue, choose, format_params, grown_input_size,
};
use coroom_codec::mediacodec::{AndroidDecoderInfo, codec_from_mime, mime};
use coroom_codec::{Codec, DecodeLimits, StreamHint, VideoFormat};

use crate::info;

#[test]
fn mime_types_map_to_codecs() {
    for codec in Codec::PREFERENCE {
        assert_eq!(codec_from_mime(mime(codec)), Some(codec));
    }
    assert_eq!(codec_from_mime("VIDEO/AVC"), Some(Codec::H264));
    assert_eq!(codec_from_mime("video/x-vnd.on2.vp9"), None);
}

#[test]
fn only_hardware_decoders_are_chosen_and_low_latency_goes_first() {
    let mut software = info("c2.android.av1.decoder", MIME_AV1);
    software.hardware = false;
    let mut secure = info("c2.example.hevc.decoder.secure", MIME_HEVC);
    secure.secure_required = true;
    let mut low = info("c2.example.avc.lowlatency", MIME_H264);
    low.low_latency = true;
    let mut zero = info("c2.example.hevc.broken", MIME_HEVC);
    zero.max_fps = 0;
    let decoders = vec![
        software,
        info("c2.example.avc.decoder", MIME_H264),
        low.clone(),
        secure,
        zero,
        info("c2.example.hevc.decoder", MIME_HEVC),
        info("c2.example.hevc.decoder", MIME_HEVC),
        info("c2.example.vp9.decoder", "video/x-vnd.on2.vp9"),
        info("bad\0name", MIME_HEVC),
    ];
    let chosen = choose(decoders);
    let summary: Vec<(Codec, Vec<&str>)> = chosen
        .iter()
        .map(|choice| {
            (
                choice.codec,
                choice
                    .components
                    .iter()
                    .map(|info| info.name.as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (Codec::Hevc, vec!["c2.example.hevc.decoder"]),
            (
                Codec::H264,
                vec!["c2.example.avc.lowlatency", "c2.example.avc.decoder"]
            ),
        ]
    );
    assert!(choose(Vec::new()).is_empty());
}

#[test]
fn limits_use_the_measured_rate_when_it_is_lower() {
    let mut av1 = info("c2.example.av1.decoder", MIME_AV1);
    assert_eq!(av1.fps_at_max(), 60);
    av1.achievable_fps = Some(47.9);
    assert_eq!(av1.fps_at_max(), 47);
    av1.achievable_fps = Some(240.0);
    assert_eq!(av1.fps_at_max(), 60, "the supported rate wins when lower");
    av1.achievable_fps = Some(f64::NAN);
    assert_eq!(av1.fps_at_max(), 60);
    av1.achievable_fps = Some(0.5);
    assert_eq!(
        av1.fps_at_max(),
        60,
        "a meaningless measurement does not count"
    );
    av1.achievable_fps = Some(30.0);
    assert_eq!(
        av1.limits(),
        DecodeLimits {
            max_width: 3840,
            max_height: 2160,
            max_fps: 30
        }
    );
}

#[test]
fn formats_follow_the_profiles_the_component_announces() {
    let mut hevc = info("c2.example.hevc.decoder", MIME_HEVC);
    assert!(hevc.supports(VideoFormat::SDR_420));
    assert!(!hevc.supports(VideoFormat::HDR10_420));
    assert!(!hevc.supports(VideoFormat::SDR_444));
    hevc.main10 = true;
    hevc.yuv444 = true;
    assert!(hevc.supports(VideoFormat::HDR10_420));
    assert!(!hevc.supports(VideoFormat::SDR_444));
    let mut avc = info("c2.example.avc.decoder", MIME_H264);
    avc.main10 = true;
    assert!(
        !avc.supports(VideoFormat::HDR10_420),
        "H.264 is 4:2:0 SDR only"
    );
}

#[test]
fn parameters_ask_for_realtime_and_low_latency_only_when_announced() {
    let mut avc = info("c2.example.avc.decoder", MIME_H264);
    let plain = format_params(&avc, Codec::H264, None, None);
    assert_eq!(
        plain.get(KEY_MIME),
        Some(&ParamValue::Str("video/avc".into()))
    );
    assert_eq!(plain.size(), Some((3840, 2160)));
    assert_eq!(plain.i32(KEY_PRIORITY), Some(0));
    assert_eq!(plain.get(KEY_LOW_LATENCY), None);
    assert_eq!(plain.get(KEY_OPERATING_RATE), None);
    assert_eq!(plain.get(KEY_MAX_WIDTH), None);
    assert_eq!(plain.get(KEY_MAX_INPUT_SIZE), None);

    avc.low_latency = true;
    avc.adaptive_playback = true;
    let hint = StreamHint {
        width: 1920,
        height: 1080,
        fps: 120,
    };
    let tuned = format_params(&avc, Codec::H264, Some(hint), Some(4 << 20));
    assert_eq!(tuned.size(), Some((1920, 1080)));
    assert_eq!(tuned.i32(KEY_LOW_LATENCY), Some(1));
    assert_eq!(tuned.i32(KEY_MAX_WIDTH), Some(3840));
    assert_eq!(tuned.i32(KEY_MAX_HEIGHT), Some(2160));
    assert_eq!(
        tuned.get(KEY_OPERATING_RATE),
        Some(&ParamValue::F32(60.0)),
        "never above what it supports"
    );
    assert_eq!(tuned.i32(KEY_MAX_INPUT_SIZE), Some(4 << 20));
    let big = StreamHint {
        width: 7680,
        height: 4320,
        fps: 30,
    };
    assert_eq!(
        format_params(&avc, Codec::H264, Some(big), None).size(),
        Some((3840, 2160))
    );
    let mut params = FormatParams::default();
    params.set(KEY_WIDTH, ParamValue::I32(1));
    params.set(KEY_WIDTH, ParamValue::I32(2));
    assert_eq!(params.iter().count(), 1);
    assert_eq!(params.i32(KEY_WIDTH), Some(2));
}

#[test]
fn crop_keys_match_the_media_format_names() {
    assert_eq!(
        [KEY_CROP_LEFT, KEY_CROP_TOP, KEY_CROP_RIGHT, KEY_CROP_BOTTOM],
        ["crop-left", "crop-top", "crop-right", "crop-bottom"]
    );
}

#[test]
fn the_input_buffer_grows_to_the_next_power_of_two() {
    assert_eq!(grown_input_size(1_000_000), 1 << 20);
    assert_eq!(grown_input_size(1 << 20), 1 << 20);
    assert_eq!(grown_input_size(usize::MAX), usize::MAX);
}

#[test]
fn the_app_can_send_the_list_as_json() {
    let json = r#"[{"name":"c2.example.av1.decoder","mime":"video/av01","hardware":true,
        "low_latency":true,"max_width":3840,"max_height":2160,"max_fps":60}]"#;
    let list: Vec<AndroidDecoderInfo> = serde_json::from_str(json).expect("JSON");
    assert_eq!(list[0].codec(), Some(Codec::Av1));
    assert!(list[0].low_latency && !list[0].main10 && list[0].achievable_fps.is_none());
}
