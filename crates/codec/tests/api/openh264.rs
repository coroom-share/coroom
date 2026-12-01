use coroom_codec::convert::bgra_to_i420;
use coroom_codec::openh264::{OpenH264Decoder, OpenH264Encoder, contains_idr};
use coroom_codec::{Codec, Decoder, Encoder, EncoderConfig, PixelFormat, RawFrame, VideoFormat};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

fn pattern(frame_id: u64) -> RawFrame {
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    let shift = frame_id as usize * 4;
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let at = (y * w + x) * 4;
            let r = ((x + shift) * 255 / w) as u8;
            let g = (y * 255 / h) as u8;
            let b = (((x + y + shift) / 4) % 256) as u8;
            data[at..at + 4].copy_from_slice(&[b, g, r, 255]);
        }
    }
    let side = 64;
    let x0 = (frame_id as usize * 9) % (w - side);
    let y0 = (frame_id as usize * 5) % (h - side);
    for y in y0..y0 + side {
        for x in x0..x0 + side {
            let at = (y * w + x) * 4;
            data[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
    }
    RawFrame::cpu(
        frame_id,
        (WIDTH, HEIGHT),
        PixelFormat::Bgra,
        WIDTH * 4,
        data,
    )
}

fn config() -> EncoderConfig {
    EncoderConfig {
        codec: Codec::H264,
        width: WIDTH,
        height: HEIGHT,
        fps: 30,
        bitrate_kbps: 4_000,
        slices: 1,
        format: VideoFormat::SDR_420,
    }
}

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    let mse = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| {
            let d = f64::from(x) - f64::from(y);
            d * d
        })
        .sum::<f64>()
        / a.len() as f64;
    if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0f64 * 255.0 / mse).log10()
    }
}

#[test]
fn thirty_frames_round_trip_with_good_luma_psnr() {
    let mut encoder = OpenH264Encoder::new();
    encoder.configure(&config()).unwrap();
    let mut decoder = OpenH264Decoder::new().unwrap();
    let mut worst = f64::INFINITY;
    for frame_id in 0..30 {
        let source = pattern(frame_id);
        let reference = bgra_to_i420(&source).unwrap();
        let slices = encoder.encode(&source).unwrap();
        assert_eq!(slices.len(), 1, "one slice per frame");
        assert_eq!((slices[0].index, slices[0].count), (0, 1));
        assert_eq!(slices[0].frame_id, frame_id);
        if frame_id == 0 {
            assert!(slices[0].keyframe, "the first frame is intra");
        }
        let decoded = decoder.decode(&slices).unwrap().expect("image");
        assert_eq!(decoded.frame_id, frame_id);
        assert_eq!((decoded.width, decoded.height), (WIDTH, HEIGHT));
        assert_eq!(decoded.format, PixelFormat::I420);
        let (y, _, _) = decoded.i420_planes().unwrap();
        let (y_ref, _, _) = reference.i420_planes().unwrap();
        worst = worst.min(psnr(y, y_ref));
    }
    assert!(worst > 30.0, "minimum Y plane PSNR: {worst:.2} dB");
}

#[test]
fn keyframes_on_request_and_bitrate_changes() {
    let mut encoder = OpenH264Encoder::new();
    encoder.configure(&config()).unwrap();
    let mut decoder = OpenH264Decoder::new().unwrap();
    let first = encoder.encode(&pattern(0)).unwrap();
    assert!(first[0].keyframe);
    let second = encoder.encode(&pattern(1)).unwrap();
    assert!(!second[0].keyframe, "without a request, the second is P");
    encoder.request_keyframe();
    let third = encoder.encode(&pattern(2)).unwrap();
    assert!(third[0].keyframe, "request_keyframe produces an intra");
    let fourth = encoder.encode(&pattern(3)).unwrap();
    assert!(!fourth[0].keyframe);

    encoder.set_bitrate(2_000).unwrap();
    let after = encoder.encode(&pattern(4)).unwrap();
    assert_eq!(after.len(), 1);
    decoder.reset();
    assert!(decoder.decode(&after).unwrap().is_some());
}

#[test]
fn i420_input_is_accepted() {
    let mut encoder = OpenH264Encoder::new();
    encoder.configure(&config()).unwrap();
    let i420 = bgra_to_i420(&pattern(0)).unwrap();
    let slices = encoder.encode(&i420).unwrap();
    assert!(slices[0].keyframe);
}

#[test]
fn bad_configurations_are_rejected() {
    let mut encoder = OpenH264Encoder::new();
    assert!(encoder.encode(&pattern(0)).is_err(), "not configured");
    assert!(encoder.set_bitrate(1_000).is_err());
    let mut odd = config();
    odd.width = 641;
    assert!(encoder.configure(&odd).is_err());
    let mut av1 = config();
    av1.codec = Codec::Av1;
    assert!(encoder.configure(&av1).is_err());
    let mut chroma = config();
    chroma.format = VideoFormat::SDR_444;
    assert!(encoder.configure(&chroma).is_err(), "no 4:4:4");
}

#[test]
fn idr_detection_reads_the_nal_type() {
    assert!(contains_idr(&[0, 0, 0, 1, 0x67, 1, 0, 0, 1, 0x65, 2]));
    assert!(!contains_idr(&[0, 0, 0, 1, 0x41, 1, 2, 3]));
    assert!(!contains_idr(&[]));
}
