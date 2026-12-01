use std::time::Duration;

pub const REFERENCE_ENCODE: Duration = Duration::from_millis(REFERENCE_ENCODE_MS);

pub const REFERENCE_ENCODE_MS: u64 = 120;

pub const CALIBRATION_FRAMES: u64 = 30;

pub fn load_factor() -> f64 {
    static FACTOR: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *FACTOR.get_or_init(|| {
        let elapsed = encode_calibration();
        let factor = (elapsed.as_secs_f64() / REFERENCE_ENCODE.as_secs_f64()).clamp(1.0, 3.0);
        println!(
            "calibration: {CALIBRATION_FRAMES} frames in {elapsed:?} (reference \
             {REFERENCE_ENCODE:?}): load factor {factor:.2}"
        );
        factor
    })
}

pub fn encode_calibration() -> Duration {
    use coroom_session::capture::Capturer;
    use coroom_session::capture::synthetic::SyntheticCapturer;
    use coroom_session::codec::openh264::OpenH264Encoder;
    use coroom_session::codec::{Codec, Encoder, EncoderConfig, VideoFormat};

    let mut capturer = SyntheticCapturer::new(640, 360, 1_000);
    let target = capturer
        .targets()
        .ok()
        .and_then(|targets| targets.into_iter().next())
        .expect("synthetic source");
    capturer.start(&target).expect("synthetic capture");
    let frames: Vec<_> = (0..CALIBRATION_FRAMES)
        .map(|_| coroom_session::loopback::to_raw_frame(capturer.next_frame().expect("frame")))
        .collect();
    let mut encoder = OpenH264Encoder::new();
    encoder
        .configure(&EncoderConfig {
            codec: Codec::H264,
            width: 640,
            height: 360,
            fps: 30,
            bitrate_kbps: 1_500,
            slices: 1,
            format: VideoFormat::SDR_420,
        })
        .expect("OpenH264");
    let started = std::time::Instant::now();
    for frame in &frames {
        encoder.encode(frame).expect("encode");
    }
    started.elapsed()
}
