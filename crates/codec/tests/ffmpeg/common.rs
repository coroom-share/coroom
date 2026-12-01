use coroom_codec::convert::bgra_to_i420;
use coroom_codec::{Codec, Decoder, Encoder, EncoderConfig, PixelFormat, RawFrame, VideoFormat};

pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 360;

pub fn pattern(frame_id: u64) -> RawFrame {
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

pub fn config(codec: Codec) -> EncoderConfig {
    EncoderConfig {
        codec,
        width: WIDTH,
        height: HEIGHT,
        fps: 30,
        bitrate_kbps: 4_000,
        slices: 1,
        format: VideoFormat::SDR_420,
    }
}

pub fn psnr(a: &[u8], b: &[u8]) -> f64 {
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

pub fn round_trip(encoder: &mut dyn Encoder, decoder: &mut dyn Decoder) -> f64 {
    let mut worst = f64::INFINITY;
    for frame_id in 0..30 {
        let source = pattern(frame_id);
        let reference = bgra_to_i420(&source).expect("conversion");
        let slices = encoder.encode(&source).expect("encoding");
        assert!(
            !slices.is_empty(),
            "frame {frame_id} comes out in its own call"
        );
        assert!(slices.iter().all(|slice| slice.frame_id == frame_id));
        if frame_id == 0 {
            assert!(
                slices.iter().any(|slice| slice.keyframe),
                "the first one is intra"
            );
        }
        let decoded = decoder.decode(&slices).expect("decoding").expect("image");
        assert_eq!((decoded.width, decoded.height), (WIDTH, HEIGHT));
        let (y, _, _) = reference.i420_planes().expect("planes");
        worst = worst.min(psnr(decoded.luma().expect("luma"), y));
    }
    worst
}

pub fn pattern_of(frame_id: u64, width: u32, height: u32) -> RawFrame {
    let (w, h) = (width as usize, height as usize);
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let at = (y * w + x) * 4;
            let r = (x * 255 / w) as u8;
            let g = (y * 255 / h) as u8;
            let b = (((x + y) / 4) % 256) as u8;
            data[at..at + 4].copy_from_slice(&[b, g, r, 255]);
        }
    }
    for y in h / 4..h / 2 {
        for x in w / 4..w / 2 {
            let at = (y * w + x) * 4;
            data[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
    }
    RawFrame::cpu(
        frame_id,
        (width, height),
        PixelFormat::Bgra,
        width * 4,
        data,
    )
}

pub fn halved_luma(frame: &RawFrame) -> Vec<u8> {
    let i420 = bgra_to_i420(frame).expect("conversion");
    let (y, _, _) = i420.i420_planes().expect("planes");
    let (w, h) = (frame.width as usize, frame.height as usize);
    let mut out = Vec::with_capacity(w * h / 4);
    for row in 0..h / 2 {
        for col in 0..w / 2 {
            let at = |dy: usize, dx: usize| u32::from(y[(2 * row + dy) * w + 2 * col + dx]);
            out.push(((at(0, 0) + at(0, 1) + at(1, 0) + at(1, 1) + 2) / 4) as u8);
        }
    }
    out
}
