use rsmpeg::avcodec::AVCodec;

use super::encode::{encode_some, probe_config};
use super::pattern::check_image;
use super::{Probed, SAMPLE_FRAMES, SAMPLE_SIDE, SAMPLES_444, with_timeout};
use crate::ffmpeg::{FfmpegDecoder, FfmpegEncoder, decoder_device, decoder_name};
use crate::openh264::OpenH264Encoder;
use crate::{Backend, Codec, Decoder, DecoderBackend, EncodedSlice, Encoder};

pub(super) type Sample = Vec<Vec<EncodedSlice>>;

pub(super) fn samples() -> Vec<(Codec, Sample)> {
    let mut out = Vec::new();
    let h264 = with_timeout("sample-h264", || {
        let mut encoder = OpenH264Encoder::new();
        encoder
            .configure(&probe_config(Codec::H264, SAMPLE_SIDE))
            .ok()?;
        Some(encode_some(&mut encoder, SAMPLE_SIDE, SAMPLE_FRAMES))
    });
    if let Some(frames) = h264.filter(|frames| !frames.is_empty()) {
        out.push((Codec::H264, frames));
    }
    let av1 = with_timeout("sample-av1", || {
        let mut encoder = FfmpegEncoder::new(Codec::Av1, Backend::Software).ok()?;
        encoder
            .configure(&probe_config(Codec::Av1, SAMPLE_SIDE))
            .ok()?;
        Some(encode_some(&mut encoder, SAMPLE_SIDE, SAMPLE_FRAMES))
    });
    if let Some(frames) = av1.filter(|frames| !frames.is_empty()) {
        out.push((Codec::Av1, frames));
    }
    out
}

pub(super) enum DecoderProbe {
    Missing,
    Unavailable(String),
    Rejected(String),
    Works,
}

pub(super) fn probe_decoder(codec: Codec, backend: DecoderBackend, sample: Sample) -> DecoderProbe {
    if backend == DecoderBackend::Vulkan
        && let Err(reason) = crate::ffmpeg::probe_child::isolated_decoder_open(codec, backend)
    {
        return DecoderProbe::Unavailable(reason);
    }
    let result = with_timeout(&format!("dec-{}-{}", codec.id(), backend.id()), move || {
        let mut decoder = FfmpegDecoder::new(codec, backend).ok()?;
        let mut decoded = 0;
        let mut wrong = None;
        for frame in &sample {
            if let Ok(Some(image)) = decoder.decode(frame) {
                decoded += 1;
                if wrong.is_none()
                    && let Err(reason) = check_image(&image)
                {
                    wrong = Some(reason);
                }
            }
        }
        let (hw, _) = decoder.output_counts();
        let works = decoded > 0 && (backend == DecoderBackend::Software || hw > 0);
        Some(match (works, wrong) {
            (false, _) => DecoderProbe::Missing,
            (true, Some(reason)) => DecoderProbe::Rejected(reason),
            (true, None) => DecoderProbe::Works,
        })
    });
    result.unwrap_or(DecoderProbe::Missing)
}

pub(super) fn opens_with_hwaccel(codec: Codec, backend: DecoderBackend) -> bool {
    let Some(device) = decoder_device(backend) else {
        return false;
    };
    let Some(av_codec) = AVCodec::find_decoder_by_name(decoder_name(codec, backend)) else {
        return false;
    };
    let has_config = (0..)
        .map_while(|index| av_codec.hw_config(index))
        .any(|config| {
            config.device_type == device
                && config.methods & crate::ffmpeg::HW_CONFIG_DEVICE_CTX != 0
        });
    has_config
        && (backend != DecoderBackend::Vulkan
            || crate::ffmpeg::probe_child::isolated_decoder_open(codec, backend).is_ok())
        && with_timeout(
            &format!("open-{}-{}", codec.id(), backend.id()),
            move || FfmpegDecoder::new(codec, backend).ok().map(|_| ()),
        )
        .is_some()
}

pub(super) fn sample_444(bytes: &[u8]) -> Sample {
    let mut frames = Vec::new();
    let mut rest = bytes;
    while let Some((len, tail)) = rest.split_first_chunk::<4>() {
        let len = u32::from_le_bytes(*len) as usize;
        let Some((data, tail)) = tail.split_at_checked(len) else {
            return Vec::new();
        };
        let frame_id = frames.len() as u64;
        frames.push(vec![EncodedSlice {
            frame_id,
            index: 0,
            count: 1,
            keyframe: frame_id == 0,
            data: data.to_vec(),
        }]);
        rest = tail;
    }
    frames
}

pub(super) fn probe_444(probed: &mut Probed) {
    let hardware: Vec<(Codec, DecoderBackend)> = probed
        .decoders
        .iter()
        .copied()
        .filter(|(_, backend)| backend.is_hardware())
        .collect();
    for (codec, backend) in hardware {
        let Some((_, bytes)) = SAMPLES_444.iter().find(|(c, _)| *c == codec) else {
            continue;
        };
        let sample = sample_444(bytes);
        if sample.is_empty() {
            continue;
        }
        match probe_decoder(codec, backend, sample) {
            DecoderProbe::Works => probed.decoders_444.push((codec, backend)),
            DecoderProbe::Rejected(reason) => probed.rejected.push(format!(
                "decode {codec} in 4:4:4 with {}: {reason}",
                crate::decoder_label(codec, backend)
            )),
            DecoderProbe::Missing | DecoderProbe::Unavailable(_) => {}
        }
    }
}
