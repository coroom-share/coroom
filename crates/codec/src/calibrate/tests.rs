use std::time::Duration;

use super::measure::{open_within, percentile};
use super::*;
use crate::{Codec, CodecError, EncodedSlice, Encoder, EncoderConfig, RawFrame, VideoFormat};

fn config() -> EncoderConfig {
    EncoderConfig {
        codec: Codec::Hevc,
        width: 64,
        height: 64,
        fps: 60,
        bitrate_kbps: 10_000,
        slices: 1,
        format: VideoFormat::SDR_420,
    }
}

#[test]
fn percentiles_and_resolution_classes() {
    let ms: Vec<Duration> = (1..=20).map(Duration::from_millis).collect();
    assert_eq!(percentile(&ms, 50), Duration::from_millis(10));
    assert_eq!(percentile(&ms, 95), Duration::from_millis(19));
    assert_eq!(percentile(&ms[..1], 95), Duration::from_millis(1));
    assert_eq!(resolution_class(1280, 720), "720p");
    assert_eq!(resolution_class(1920, 1080), "1080p");
    assert_eq!(resolution_class(2560, 1440), "1440p");
    assert_eq!(resolution_class(3840, 2160), "2160p");
    assert_eq!(resolution_class(7680, 4320), "larger");
}

struct Fake {
    delay: Duration,
}

impl Encoder for Fake {
    fn codec(&self) -> Codec {
        Codec::Hevc
    }
    fn backend(&self) -> Backend {
        Backend::Software
    }
    fn configure(&mut self, _: &EncoderConfig) -> Result<(), CodecError> {
        Ok(())
    }
    fn set_bitrate(&mut self, _: u32) -> Result<(), CodecError> {
        Ok(())
    }
    fn request_keyframe(&mut self) {}
    fn encode(&mut self, frame: &RawFrame) -> Result<Vec<EncodedSlice>, CodecError> {
        std::thread::sleep(self.delay);
        Ok(vec![EncodedSlice {
            frame_id: frame.frame_id,
            index: 0,
            count: 1,
            keyframe: frame.frame_id == 0,
            data: vec![0u8; 2_000],
        }])
    }
}

#[test]
fn measuring_a_fake_encoder_counts_only_after_warmup() {
    let config = config();
    let measured = measure(Backend::Software, &config, || {
        Ok(Box::new(Fake {
            delay: Duration::from_millis(1),
        }) as Box<dyn Encoder>)
    });
    assert!(measured.opened, "{measured}");
    assert!(
        (MIN_SAMPLES as u32..=FRAMES - WARMUP).contains(&measured.samples),
        "{measured}"
    );
    coroom_testkit::timing_assert!(
        measured.samples == FRAMES - WARMUP,
        "{} samples of {}: the encoding budget ran out",
        measured.samples,
        FRAMES - WARMUP
    );
    assert!(measured.p50 >= Duration::from_millis(1));
    assert!(measured.p95 >= measured.p50);
    assert_eq!(measured.kbit_s, 960);
    assert_eq!(measured.peak_ratio_milli, 96);
    assert!(measured.fits());
    let failed = measure(Backend::Nvenc, &config, || Err("no GPU".to_owned()));
    assert!(!failed.opened);
    assert!(failed.note.as_deref().unwrap_or("").contains("no GPU"));
    let (release, hang) = std::sync::mpsc::channel::<()>();
    let stuck = open_within(Duration::from_millis(50), move || {
        let _ = hang.recv();
        Err("late".to_owned())
    });
    let Err(reason) = stuck else {
        panic!("it should not open");
    };
    assert!(reason.contains("abandoned"), "{reason}");
    drop(release);
    assert!(pick(&[failed, measured.clone()]).is_some_and(|r| r.backend == Backend::Software));
}
