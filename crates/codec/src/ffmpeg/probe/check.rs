use std::time::{Duration, Instant};

use super::pattern::{check_image, split_frames};
use super::{CHECK_FRAMES, ENCODE_SIDE, SAMPLE_FRAMES, test_pattern};
use crate::{Codec, DecoderBackend, EncodedSlice, Encoder};

pub(super) fn check_encoder(
    encoder: &mut dyn Encoder,
    codec: Codec,
    deadline: Instant,
) -> Result<Vec<Vec<EncodedSlice>>, String> {
    let mut decoder = crate::select::create_decoder(codec, DecoderBackend::Software)
        .map_err(|err| format!("no software decoder to check it: {err}"))?;
    let mut sample = Vec::new();
    let (mut encoded, mut decoded) = (0u64, 0u64);
    let mut times = Vec::with_capacity(CHECK_FRAMES as usize);
    let mut late = 0u64;
    let started = Instant::now();
    for frame_id in 0..CHECK_FRAMES {
        if Instant::now() >= deadline {
            times.sort_unstable();
            let ms = |d: Option<&Duration>| d.map_or(0.0, |d| d.as_secs_f64() * 1000.0);
            return Err(format!(
                "the image check did not finish: {frame_id} of {CHECK_FRAMES} frames in {:.0} s \
                 (encoding one took {:.0} ms median and {:.0} ms at most; {late} did not come \
                 out on the first try)",
                started.elapsed().as_secs_f64(),
                ms(times.get(times.len() / 2)),
                ms(times.last()),
            ));
        }
        let at = Instant::now();
        let slices = encoder
            .encode(&test_pattern(ENCODE_SIDE, frame_id))
            .map_err(|err| format!("error encoding frame {frame_id}: {err}"))?;
        times.push(at.elapsed());
        if !slices.iter().any(|slice| slice.frame_id == frame_id) {
            late += 1;
        }
        for frame in split_frames(slices) {
            encoded += 1;
            let id = frame[0].frame_id;
            if (sample.len() as u64) < SAMPLE_FRAMES {
                sample.push(frame.clone());
            }
            match decoder.decode(&frame) {
                Ok(Some(image)) => {
                    decoded += 1;
                    check_image(&image)?;
                }
                Ok(None) => {}
                Err(err) => {
                    return Err(format!("its stream does not decode (frame {id}): {err}"));
                }
            }
        }
    }
    if encoded < CHECK_FRAMES / 2 || decoded + 2 < encoded {
        return Err(format!(
            "of {CHECK_FRAMES} frames, {encoded} came out encoded and {decoded} decoded"
        ));
    }
    Ok(sample)
}
