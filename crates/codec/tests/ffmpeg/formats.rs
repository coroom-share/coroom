use coroom_codec::convert::to_p010;
use coroom_codec::ffmpeg::{FfmpegDecoder, FfmpegEncoder};
use coroom_codec::{
    Backend, Codec, ColorSpace, Decoder, DecoderBackend, Encoder, EncoderConfig, PixelFormat,
    VideoFormat, decoder_supports, encoder_supports,
};

use crate::common::{HEIGHT, WIDTH, config, pattern};

#[test]
fn av1_hdr10_round_trip_keeps_ten_bits_and_pq() {
    let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).unwrap();
    encoder
        .configure(&EncoderConfig {
            format: VideoFormat::HDR10_420,
            ..config(Codec::Av1)
        })
        .unwrap();
    assert!(encoder.unused_options().is_empty());
    let mut decoder = FfmpegDecoder::new(Codec::Av1, DecoderBackend::Software).unwrap();
    let mut worst = f64::INFINITY;
    let word = |plane: &[u8], i: usize| {
        f64::from(u16::from_le_bytes([plane[2 * i], plane[2 * i + 1]]) >> 6)
    };
    for frame_id in 0..10 {
        let source = pattern(frame_id);
        let reference = to_p010(&source).unwrap();
        let slices = encoder.encode(&source).unwrap();
        let Some(decoded) = decoder.decode(&slices).unwrap() else {
            continue;
        };
        assert_eq!(decoded.format, PixelFormat::P010);
        assert_eq!(decoded.color, ColorSpace::HDR10, "the VUI says BT.2020 PQ");
        let (y, _) = decoded.p010_planes().unwrap();
        let (y_ref, _) = reference.p010_planes().unwrap();
        let n = (WIDTH * HEIGHT) as usize;
        let mse = (0..n)
            .map(|i| (word(y, i) - word(y_ref, i)).powi(2))
            .sum::<f64>()
            / n as f64;
        let psnr = 10.0 * (1023.0f64 * 1023.0 / mse.max(1e-9)).log10();
        worst = worst.min(psnr);
    }
    println!("AV1 HDR10 SVT-AV1 → dav1d: minimum Y PSNR {worst:.2} dB");
    assert!(worst > 30.0 && worst.is_finite(), "{worst:.2} dB");
}

#[test]
fn format_tables_match_the_software_codecs() {
    assert!(decoder_supports(
        Codec::Av1,
        DecoderBackend::Software,
        VideoFormat::SDR_444
    ));
    assert!(decoder_supports(
        Codec::Hevc,
        DecoderBackend::Software,
        VideoFormat::HDR10_420
    ));
    assert!(!decoder_supports(
        Codec::H264,
        DecoderBackend::Software,
        VideoFormat::SDR_444
    ));
    assert!(!encoder_supports(
        Codec::Av1,
        Backend::Software,
        VideoFormat::SDR_444
    ));
    assert!(!encoder_supports(
        Codec::H264,
        Backend::Software,
        VideoFormat::HDR10_420
    ));
    assert!(encoder_supports(
        Codec::Av1,
        Backend::Software,
        VideoFormat::HDR10_420
    ));
    assert!(encoder_supports(
        Codec::Hevc,
        Backend::Nvenc,
        VideoFormat::SDR_444
    ));
    assert!(!encoder_supports(
        Codec::Av1,
        Backend::Nvenc,
        VideoFormat::SDR_444
    ));
}
