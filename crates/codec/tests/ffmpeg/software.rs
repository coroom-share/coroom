use coroom_codec::convert::bgra_to_i420;
use coroom_codec::ffmpeg::{FfmpegDecoder, FfmpegEncoder};
use coroom_codec::openh264::{OpenH264Decoder, OpenH264Encoder};
use coroom_codec::{Backend, Codec, Decoder, DecoderBackend, EncodedSlice, Encoder, RawFrame};

use crate::common::{config, pattern, round_trip};

#[test]
fn av1_svt_to_dav1d_round_trip_has_good_psnr() {
    let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).unwrap();
    encoder.configure(&config(Codec::Av1)).unwrap();
    assert_eq!(
        encoder.unused_options(),
        &[] as &[String],
        "SVT-AV1 recognizes every option"
    );
    let mut decoder = FfmpegDecoder::new(Codec::Av1, DecoderBackend::Software).unwrap();
    let worst = round_trip(&mut encoder, &mut decoder);
    println!("AV1 SVT-AV1 → dav1d: minimum Y PSNR {worst:.2} dB");
    assert!(worst > 30.0, "minimum Y plane PSNR: {worst:.2} dB");
}

#[test]
fn h264_from_ffmpeg_and_openh264_are_interchangeable() {
    let mut encoder = OpenH264Encoder::new();
    encoder.configure(&config(Codec::H264)).unwrap();
    let mut decoder = FfmpegDecoder::new(Codec::H264, DecoderBackend::Software).unwrap();
    let worst = round_trip(&mut encoder, &mut decoder);
    println!("H.264 OpenH264 → FFmpeg h264: minimum Y PSNR {worst:.2} dB");
    assert!(worst > 30.0, "{worst:.2} dB");

    let mut encoder = OpenH264Encoder::new();
    encoder.configure(&config(Codec::H264)).unwrap();
    let mut decoder = OpenH264Decoder::new().unwrap();
    let reference = round_trip(&mut encoder, &mut decoder);
    assert!(
        (worst - reference).abs() < 0.5,
        "{worst:.2} versus {reference:.2} dB"
    );
}

#[test]
fn svt_av1_bitrate_changes_reopen_and_restart_with_an_intra() {
    let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).unwrap();
    encoder.configure(&config(Codec::Av1)).unwrap();
    let mut decoder = FfmpegDecoder::new(Codec::Av1, DecoderBackend::Software).unwrap();
    for frame_id in 0..5 {
        let slices = encoder.encode(&pattern(frame_id)).unwrap();
        assert!(decoder.decode(&slices).unwrap().is_some());
    }
    encoder.set_bitrate(1_500).unwrap();
    assert_eq!(encoder.reopened(), 1);
    let after = encoder.encode(&pattern(5)).unwrap();
    assert!(after.iter().any(|slice| slice.keyframe));
    decoder.reset();
    assert!(decoder.decode(&after).unwrap().is_some());
    encoder.set_bitrate(1_500).unwrap();
    assert_eq!(encoder.reopened(), 1);
}

#[test]
fn svt_av1_honours_keyframe_requests() {
    let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).unwrap();
    encoder.configure(&config(Codec::Av1)).unwrap();
    let keyframe = |slices: &[EncodedSlice]| slices.iter().any(|slice| slice.keyframe);
    assert!(keyframe(&encoder.encode(&pattern(0)).unwrap()));
    assert!(
        !keyframe(&encoder.encode(&pattern(1)).unwrap()),
        "without a request, P"
    );
    encoder.request_keyframe();
    assert!(
        keyframe(&encoder.encode(&pattern(2)).unwrap()),
        "request_keyframe gives an intra"
    );
    assert!(!keyframe(&encoder.encode(&pattern(3)).unwrap()));
}

#[test]
fn ffmpeg_encoders_accept_i420_and_new_sizes() {
    let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).unwrap();
    encoder.configure(&config(Codec::Av1)).unwrap();
    let i420 = bgra_to_i420(&pattern(0)).unwrap();
    assert!(!encoder.encode(&i420).unwrap().is_empty());
    let mut small = bgra_to_i420(&pattern(1)).unwrap();
    small.width = 320;
    small.height = 180;
    small.stride = 320;
    small.data.truncate(RawFrame::i420_len(320, 180));
    let slices = encoder.encode(&small).unwrap();
    assert!(slices.iter().any(|slice| slice.keyframe));
    assert_eq!(encoder.reopened(), 1);
    let mut decoder = FfmpegDecoder::new(Codec::Av1, DecoderBackend::Software).unwrap();
    let decoded = decoder.decode(&slices).unwrap().expect("image");
    assert_eq!((decoded.width, decoded.height), (320, 180));
}
