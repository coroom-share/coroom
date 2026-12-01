use rsmpeg::ffi;

use super::decode::{DecoderProbe, Sample, opens_with_hwaccel, probe_444, probe_decoder, samples};
use super::encode::{EncoderProbe, probe_encoder};
use super::{Probed, platform_decoders, platform_encoders};
use crate::ffmpeg::FfmpegDecoder;
use crate::{Codec, DecoderBackend};

pub(crate) fn probe() -> Probed {
    crate::ffmpeg::init_logging();
    crate::ffmpeg::set_log_level(ffi::AV_LOG_QUIET);
    let mut probed = Probed::default();
    let hevc_sample = probe_encoders(&mut probed);
    let mut samples = samples();
    if let Some(sample) = hevc_sample {
        samples.push((Codec::Hevc, sample));
    }
    probe_decoders(&mut probed, &samples);
    probe_444(&mut probed);
    crate::ffmpeg::set_log_level(crate::ffmpeg::default_log_level());
    probed
}

fn probe_encoders(probed: &mut Probed) -> Option<Sample> {
    let mut hevc_sample = None;
    for codec in Codec::PREFERENCE {
        for backend in platform_encoders() {
            let label = || {
                format!(
                    "encode {codec} with {}",
                    crate::encoder_label(codec, backend)
                )
            };
            match probe_encoder(codec, backend) {
                EncoderProbe::Missing => {}
                EncoderProbe::Unavailable(reason) if backend.is_hardware() => {
                    probed.unavailable.push(format!("{}: {reason}", label()));
                }
                EncoderProbe::Unavailable(_) => {}
                EncoderProbe::Rejected(reason) => {
                    probed.rejected.push(format!("{}: {reason}", label()));
                }
                EncoderProbe::Works(sample) => {
                    if codec == Codec::Hevc && hevc_sample.is_none() && !sample.is_empty() {
                        hevc_sample = Some(sample);
                    }
                    probed.encoders.push((codec, backend));
                }
            }
        }
    }
    hevc_sample
}

fn probe_decoders(probed: &mut Probed, samples: &[(Codec, Sample)]) {
    for codec in [Codec::H264, Codec::Av1, Codec::Hevc] {
        let sample = samples
            .iter()
            .find(|(c, _)| *c == codec)
            .map(|(_, frames)| frames.clone());
        for backend in platform_decoders() {
            let label = || {
                format!(
                    "decode {codec} with {}",
                    crate::decoder_label(codec, backend)
                )
            };
            let works = match sample.clone() {
                Some(sample) => match probe_decoder(codec, backend, sample) {
                    DecoderProbe::Works => true,
                    DecoderProbe::Missing => false,
                    DecoderProbe::Unavailable(reason) => {
                        probed.unavailable.push(format!("{}: {reason}", label()));
                        false
                    }
                    DecoderProbe::Rejected(reason) => {
                        probed.rejected.push(format!("{}: {reason}", label()));
                        false
                    }
                },
                None if backend == DecoderBackend::Software => {
                    FfmpegDecoder::new(codec, backend).is_ok()
                }
                None if codec == Codec::Hevc => {
                    probed.decoders.contains(&(Codec::H264, backend))
                        && opens_with_hwaccel(codec, backend)
                }
                None => false,
            };
            if works {
                probed.decoders.push((codec, backend));
            }
        }
    }
    let rank = |codec: Codec| Codec::PREFERENCE.iter().position(|c| *c == codec);
    probed
        .decoders
        .sort_by_key(|&(codec, backend)| (rank(codec), backend));
}
