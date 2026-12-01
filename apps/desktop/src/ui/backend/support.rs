use super::*;

pub fn video_support(hdr_display: Option<bool>) -> VideoSupport {
    use coroom_session::codec::{
        Codec, DecoderSet, EncoderSet, VideoFormat, encoder_label, encoder_supports,
    };
    let encoders = EncoderSet::probe();
    let decoders = DecoderSet::probe();
    static LOGGED: std::sync::Once = std::sync::Once::new();
    LOGGED.call_once(|| {
        let caps = coroom_session::codec::Capabilities::probe();
        for line in &caps.unavailable {
            tracing::info!("not available: {line}");
        }
        for line in &caps.rejected {
            tracing::warn!("dropped by the image check: {line}");
        }
    });
    let encodes = |format: VideoFormat| -> Vec<(Codec, String)> {
        Codec::PREFERENCE
            .into_iter()
            .filter_map(|codec| {
                let (_, backend) = encoders
                    .available()
                    .iter()
                    .find(|&&(c, b)| c == codec && encoder_supports(c, b, format))?;
                Some((
                    codec,
                    format!("{codec} ({})", encoder_label(codec, *backend)),
                ))
            })
            .collect()
    };
    let decodes = |format: VideoFormat| -> Vec<Codec> {
        Codec::PREFERENCE
            .into_iter()
            .filter(|codec| decoders.preferred_supports(*codec, format))
            .collect()
    };
    VideoSupport {
        yuv444: encodes(VideoFormat::SDR_444),
        hdr10: encodes(VideoFormat::HDR10_420),
        decode_yuv444: decodes(VideoFormat::SDR_444),
        decode_hdr10: decodes(VideoFormat::HDR10_420),
        hdr_display,
    }
}
