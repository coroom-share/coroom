use std::time::{Duration, Instant};

use super::check::check_encoder;
use super::decode::sample_444;
use super::encode::probe_config;
use super::pattern::{check_image, luma_psnr};
use super::*;
use crate::ffmpeg::{FfmpegDecoder, FfmpegEncoder};
use crate::{CodecError, Decoder, EncodedSlice, Encoder, EncoderConfig, PixelFormat, RawFrame};

const SAMPLE_444_SIDE: u32 = ENCODE_SIDE;

const SAMPLE_444_FRAMES: u64 = 10;

fn svt_av1() -> FfmpegEncoder {
    let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).expect("SVT-AV1");
    encoder
        .configure(&probe_config(Codec::Av1, ENCODE_SIDE))
        .expect("configure");
    encoder
}

fn far() -> Instant {
    Instant::now() + Duration::from_secs(3600)
}

#[test]
fn a_check_out_of_time_says_how_far_it_got() {
    let mut encoder = svt_av1();
    let deadline = Instant::now() + Duration::from_millis(300);
    let reason = check_encoder(&mut encoder, Codec::Av1, deadline)
        .err()
        .unwrap_or_default();
    if !reason.is_empty() {
        assert!(reason.contains("did not finish"), "{reason}");
        assert!(
            reason.contains(&format!("of {CHECK_FRAMES} frames")),
            "{reason}"
        );
        assert!(reason.contains("ms median"), "{reason}");
    }
    let reason = check_encoder(&mut encoder, Codec::Av1, Instant::now())
        .expect_err("without time nothing is checked");
    assert!(reason.contains("0 of 300 frames"), "{reason}");
}

#[test]
fn the_444_samples_decode_to_the_pattern() {
    for (codec, bytes) in SAMPLES_444 {
        let sample = sample_444(bytes);
        assert_eq!(sample.len() as u64, SAMPLE_444_FRAMES, "{codec}");
        let mut decoder = FfmpegDecoder::new(codec, DecoderBackend::Software).expect("decoder");
        let mut decoded = 0;
        for frame in &sample {
            if let Some(image) = decoder.decode(frame).expect("decodes") {
                assert_eq!(image.format, PixelFormat::I444, "{codec}");
                let psnr = luma_psnr(&image).expect("PSNR");
                assert!(psnr >= MIN_PSNR_DB, "{codec}: {psnr:.1} dB");
                decoded += 1;
            }
        }
        assert!(decoded + 2 >= SAMPLE_444_FRAMES, "{codec}: {decoded}");
    }
    assert!(sample_444(&[9, 0, 0, 0, 1]).is_empty(), "truncated");
}

#[test]
#[ignore = "generates the input of tools/probe-samples.sh"]
fn write_the_444_pattern() {
    let path = std::env::var("COROOM_PATTERN_OUT").expect("COROOM_PATTERN_OUT");
    let mut raw = Vec::new();
    for frame_id in 0..SAMPLE_444_FRAMES {
        let image =
            crate::convert::bgra_to_i444(&test_pattern(SAMPLE_444_SIDE, frame_id)).expect("I444");
        raw.extend_from_slice(&image.data);
    }
    std::fs::write(path, raw).expect("write the pattern");
}

#[test]
fn the_pattern_matches_itself_and_not_another_frame() {
    let mut image = crate::convert::bgra_to_i420(&test_pattern(ENCODE_SIDE, 7)).unwrap();
    assert_eq!(luma_psnr(&image), Some(f64::INFINITY));
    assert!(check_image(&image).is_ok());
    image.frame_id = 40;
    let psnr = luma_psnr(&image).unwrap();
    assert!(psnr < MIN_PSNR_DB, "{psnr}");
    assert!(check_image(&image).unwrap_err().contains("does not match"));
}

#[test]
fn a_healthy_encoder_passes_the_image_check() {
    let sample = check_encoder(&mut svt_av1(), Codec::Av1, far()).expect("healthy SVT-AV1");
    assert_eq!(sample.len() as u64, SAMPLE_FRAMES);
    assert!(
        sample[0][0].keyframe,
        "the sample starts with an intra frame"
    );
}

struct Corrupting(FfmpegEncoder);

impl Encoder for Corrupting {
    fn codec(&self) -> Codec {
        self.0.codec()
    }

    fn backend(&self) -> Backend {
        self.0.backend()
    }

    fn configure(&mut self, config: &EncoderConfig) -> Result<(), CodecError> {
        self.0.configure(config)
    }

    fn set_bitrate(&mut self, bitrate_kbps: u32) -> Result<(), CodecError> {
        self.0.set_bitrate(bitrate_kbps)
    }

    fn request_keyframe(&mut self) {
        self.0.request_keyframe();
    }

    fn encode(&mut self, frame: &RawFrame) -> Result<Vec<EncodedSlice>, CodecError> {
        let mut slices = self.0.encode(frame)?;
        for slice in slices.iter_mut().filter(|slice| !slice.keyframe) {
            let len = slice.data.len();
            for byte in &mut slice.data[len / 2..] {
                *byte ^= 0x5A;
            }
        }
        Ok(slices)
    }
}

#[test]
fn an_encoder_with_damaged_frames_is_rejected() {
    let reason = check_encoder(&mut Corrupting(svt_av1()), Codec::Av1, far())
        .expect_err("damaged video does not pass");
    assert!(
        reason.contains("does not match") || reason.contains("does not decode"),
        "{reason}"
    );
}
