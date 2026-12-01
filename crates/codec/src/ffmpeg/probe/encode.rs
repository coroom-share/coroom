use std::time::Instant;

use rsmpeg::avcodec::AVCodec;

use super::check::check_encoder;
use super::{
    CHECK_BUDGET, CHECK_TIMEOUT, ENCODE_ATTEMPTS, ENCODE_SIDE, PROBE_TIMEOUT, test_pattern,
    with_timeout, with_timeout_of,
};
use crate::ffmpeg::{FfmpegEncoder, encoder_name};
use crate::{Backend, Codec, EncodedSlice, Encoder, EncoderConfig};

pub(super) fn probe_config(codec: Codec, side: u32) -> EncoderConfig {
    EncoderConfig {
        codec,
        width: side,
        height: side,
        fps: 30,
        bitrate_kbps: 1_000,
        slices: 1,
        format: crate::VideoFormat::SDR_420,
    }
}

pub(super) fn encode_some(
    encoder: &mut dyn Encoder,
    side: u32,
    frames: u64,
) -> Vec<Vec<EncodedSlice>> {
    let mut out = Vec::new();
    for frame_id in 0..ENCODE_ATTEMPTS + frames {
        match encoder.encode(&test_pattern(side, frame_id)) {
            Ok(slices) if !slices.is_empty() => {
                out.push(slices);
                if out.len() as u64 >= frames {
                    break;
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    out
}

pub(super) enum EncoderProbe {
    Missing,
    Unavailable(String),
    Rejected(String),
    Works(Vec<Vec<EncodedSlice>>),
}

pub(in crate::ffmpeg) fn open_and_encode(codec: Codec, backend: Backend) -> Result<(), String> {
    if let Some(device) = crate::ffmpeg::encoder_device(backend) {
        crate::ffmpeg::create_device(device)?;
    }
    let mut encoder = FfmpegEncoder::new(codec, backend).map_err(|err| err.to_string())?;
    encoder
        .configure(&probe_config(codec, ENCODE_SIDE))
        .map_err(|err| format!("does not open: {err}"))?;
    if encode_some(&mut encoder, ENCODE_SIDE, 1).is_empty() {
        return Err("opens, but produces no frame".to_owned());
    }
    Ok(())
}

pub(super) fn probe_encoder(codec: Codec, backend: Backend) -> EncoderProbe {
    let compiled = encoder_name(codec, backend)
        .and_then(AVCodec::find_encoder_by_name)
        .is_some();
    if !compiled {
        return EncoderProbe::Missing;
    }
    if backend == Backend::VulkanVideo
        && let Err(reason) = crate::ffmpeg::probe_child::isolated_encoder_open(codec, backend)
    {
        return EncoderProbe::Unavailable(reason);
    }
    let opened = with_timeout(&format!("{}-{}", codec.id(), backend.id()), move || {
        Some(open_and_encode(codec, backend))
    });
    match opened {
        Some(Ok(())) => {}
        Some(Err(reason)) => return EncoderProbe::Unavailable(reason),
        None => {
            return EncoderProbe::Unavailable(format!(
                "did not answer within {} s",
                PROBE_TIMEOUT.as_secs()
            ));
        }
    }
    if !backend.is_hardware() {
        return EncoderProbe::Works(Vec::new());
    }
    let checked = with_timeout_of(
        CHECK_TIMEOUT,
        &format!("check-{}-{}", codec.id(), backend.id()),
        move || {
            let mut encoder = FfmpegEncoder::new(codec, backend).ok()?;
            encoder.configure(&probe_config(codec, ENCODE_SIDE)).ok()?;
            Some(check_encoder(
                &mut encoder,
                codec,
                Instant::now() + CHECK_BUDGET,
            ))
        },
    );
    match checked {
        Some(Ok(sample)) => EncoderProbe::Works(sample),
        Some(Err(reason)) => EncoderProbe::Rejected(reason),
        None => EncoderProbe::Rejected(format!(
            "the image check did not finish within {} s",
            CHECK_TIMEOUT.as_secs()
        )),
    }
}
