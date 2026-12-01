use coroom_codec::convert::bgra_to_i420;
use coroom_codec::ffmpeg::{FfmpegDecoder, FfmpegEncoder};
use coroom_codec::{
    Backend, Codec, Decoder, DecoderBackend, Encoder, EncoderConfig, RateMode, VideoFormat,
};

use crate::scene::{FPS, HEIGHT, PHASE, Rng, WIDTH, frame, psnr};

#[derive(Default, Clone, Copy)]
pub struct Phase {
    pub bytes: u64,
    pub largest: usize,
    pub psnr: f64,
    pub measured: u32,
    pub intras: u32,
    pub largest_intra: usize,
}

pub fn run(
    codec: Codec,
    backend: Backend,
    mode: RateMode,
    cap: u32,
) -> Result<([Phase; 4], String), String> {
    let mut encoder = FfmpegEncoder::new(codec, backend).map_err(|err| err.to_string())?;
    encoder.set_rate_mode(mode);
    encoder
        .configure(&EncoderConfig {
            codec,
            width: WIDTH,
            height: HEIGHT,
            fps: FPS,
            bitrate_kbps: cap,
            slices: 1,
            format: VideoFormat::SDR_420,
        })
        .map_err(|err| err.to_string())?;
    let mut decoder =
        FfmpegDecoder::new(codec, DecoderBackend::Software).map_err(|err| err.to_string())?;
    let mut rng = Rng(0x5EED);
    let mut phases = [Phase::default(); 4];
    for frame_id in 0..PHASE * 4 {
        let source = frame(frame_id, &mut rng);
        let slices = encoder.encode(&source).map_err(|err| err.to_string())?;
        let size: usize = slices.iter().map(|slice| slice.data.len()).sum();
        let phase = &mut phases[(frame_id / PHASE) as usize];
        phase.bytes += size as u64;
        if frame_id > 0 {
            phase.largest = phase.largest.max(size);
            if slices.iter().any(|slice| slice.keyframe) {
                phase.intras += 1;
                phase.largest_intra = phase.largest_intra.max(size);
            }
        }
        if slices.is_empty() {
            continue;
        }
        let decoded = decoder.decode(&slices).ok().flatten();
        if frame_id % 10 == 5
            && let Some(decoded) = decoded
        {
            let reference = bgra_to_i420(&source).map_err(|err| err.to_string())?;
            let (y, _, _) = reference.i420_planes().ok_or("planes")?;
            phase.psnr += psnr(decoded.luma().ok_or("luma")?, y);
            phase.measured += 1;
        }
    }
    let opened = encoder
        .rate_control_info()
        .map(ToString::to_string)
        .unwrap_or_default();
    Ok((phases, opened))
}
