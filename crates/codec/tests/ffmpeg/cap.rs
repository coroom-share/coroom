use std::time::Duration;

use coroom_codec::ffmpeg::{FfmpegDecoder, FfmpegEncoder};
use coroom_codec::openh264::{OpenH264Decoder, OpenH264Encoder};
use coroom_codec::{Backend, Codec, Decoder, DecoderBackend, Encoder};

use crate::common::{config, halved_luma, pattern_of, psnr};

#[test]
fn the_cpu_encoders_reduce_frames_larger_than_the_cap() {
    type Case = (Box<dyn Encoder>, Box<dyn Decoder>, &'static str);
    let cases: Vec<Case> = vec![
        (
            Box::new(FfmpegEncoder::new(Codec::Av1, Backend::Software).unwrap()),
            Box::new(FfmpegDecoder::new(Codec::Av1, DecoderBackend::Software).unwrap()),
            "SVT-AV1",
        ),
        (
            Box::new(OpenH264Encoder::new()),
            Box::new(OpenH264Decoder::new().unwrap()),
            "OpenH264",
        ),
    ];
    for (mut encoder, mut decoder, name) in cases {
        encoder.configure(&config(encoder.codec())).unwrap();
        assert_eq!(encoder.output_size(), None, "{name}: no frames yet");
        let big = pattern_of(0, 1280, 720);
        let slices = encoder.encode(&big).expect("encoding");
        assert!(!slices.is_empty(), "{name}: the first frame comes out");
        assert!(slices.iter().any(|slice| slice.keyframe), "{name}: intra");
        let decoded = decoder.decode(&slices).unwrap().expect("image");
        assert_eq!((decoded.width, decoded.height), (640, 360), "{name}");
        assert_eq!(encoder.output_size(), Some((640, 360)), "{name}");
        let scale = encoder
            .cpu_scale()
            .unwrap_or_else(|| panic!("{name}: measured reduction"));
        assert_eq!((scale.from, scale.to), ((1280, 720), (640, 360)), "{name}");
        assert!(scale.took > Duration::ZERO, "{name}: unmeasured reduction");
        coroom_testkit::timing_assert!(
            scale.took < Duration::from_secs(1),
            "{name}: the CPU reduction took {:?}",
            scale.took
        );
        println!("{name}: CPU reduction {scale}");
        let reference = halved_luma(&big);
        let worst = psnr(decoded.luma().expect("luma"), &reference);
        println!("{name}: Y PSNR of the reduced frame against the 2 × 2 average: {worst:.2} dB");
        assert!(worst > 28.0, "{name}: {worst:.2} dB");
        let mut steady = Vec::new();
        for id in 1..6 {
            let slices = encoder.encode(&pattern_of(id, 1280, 720)).unwrap();
            assert!(
                decoder.decode(&slices).unwrap().is_some(),
                "{name}: frame {id}"
            );
            let scale = encoder
                .cpu_scale()
                .unwrap_or_else(|| panic!("{name}: measured reduction"));
            steady.push(scale.took.as_secs_f64() * 1000.0);
        }
        println!("{name}: CPU reduction of the following ones, in ms: {steady:.2?}");
        let small = pattern_of(6, 320, 180);
        let slices = encoder.encode(&small).unwrap();
        assert!(
            slices.iter().any(|slice| slice.keyframe),
            "{name}: new size, intra"
        );
        decoder.reset();
        let decoded = decoder.decode(&slices).unwrap().expect("image");
        assert_eq!((decoded.width, decoded.height), (320, 180), "{name}");
        assert_eq!(encoder.output_size(), Some((320, 180)), "{name}");
        assert_eq!(encoder.cpu_scale(), None, "{name}: no reduction");
        let slices = encoder.encode(&pattern_of(7, 1280, 720)).unwrap();
        decoder.reset();
        let decoded = decoder.decode(&slices).unwrap().expect("image");
        assert_eq!((decoded.width, decoded.height), (640, 360), "{name}");
    }
}

#[test]
fn bitrate_changes_keep_the_reduced_stream_size() {
    let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).unwrap();
    encoder.configure(&config(Codec::Av1)).unwrap();
    let mut decoder = FfmpegDecoder::new(Codec::Av1, DecoderBackend::Software).unwrap();
    let slices = encoder.encode(&pattern_of(0, 1280, 720)).unwrap();
    assert!(decoder.decode(&slices).unwrap().is_some());
    let reopened = encoder.reopened();
    encoder.set_bitrate(1_500).unwrap();
    assert_eq!(encoder.reopened(), reopened + 1);
    let slices = encoder.encode(&pattern_of(1, 1280, 720)).unwrap();
    assert_eq!(
        encoder.reopened(),
        reopened + 1,
        "the size did not change: no second reopen"
    );
    decoder.reset();
    let decoded = decoder.decode(&slices).unwrap().expect("image");
    assert_eq!((decoded.width, decoded.height), (640, 360));
}
