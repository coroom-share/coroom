use super::*;

pub fn codec_choices() -> Vec<Pick<CodecChoice>> {
    vec![
        pick(CodecChoice::Auto, t!("host-automatic")),
        pick(CodecChoice::Av1, "AV1"),
        pick(CodecChoice::Hevc, "HEVC"),
        pick(CodecChoice::H264, "H.264"),
    ]
}

pub fn encoder_choices() -> Vec<Pick<EncoderChoice>> {
    let mut encoders = vec![pick(EncoderChoice::Auto, t!("host-automatic"))];
    encoders.extend(
        [
            (EncoderChoice::Nvenc, "NVENC (NVIDIA)"),
            (EncoderChoice::Amf, "AMF (AMD)"),
            (EncoderChoice::Qsv, "Quick Sync (Intel)"),
            (EncoderChoice::Vulkan, "Vulkan Video"),
            (EncoderChoice::Vaapi, "VA-API"),
        ]
        .into_iter()
        .filter(|(c, _)| cfg!(target_os = "linux") || *c != EncoderChoice::Vaapi)
        .map(|(c, label)| pick(c, label)),
    );
    encoders.push(pick(EncoderChoice::Software, t!("host-by-software")));
    encoders
}

pub fn codec_of(choice: CodecChoice) -> Option<coroom_session::codec::Codec> {
    use coroom_session::codec::Codec;
    match choice {
        CodecChoice::Auto => None,
        CodecChoice::Av1 => Some(Codec::Av1),
        CodecChoice::Hevc => Some(Codec::Hevc),
        CodecChoice::H264 => Some(Codec::H264),
    }
}

pub(super) fn join_codecs(names: impl Iterator<Item = String>) -> String {
    let names: Vec<String> = names.collect();
    join_names(&names)
}

pub fn chroma_hint(app: &App) -> String {
    chroma_hint_for(
        app.video_support.as_ref(),
        codec_of(app.settings.video.codec),
    )
}

pub fn chroma_hint_for(
    support: Option<&crate::ui::app::VideoSupport>,
    codec: Option<coroom_session::codec::Codec>,
) -> String {
    let lead = t!("host-chroma-lead");
    let Some(support) = support else {
        return t!("host-chroma-checking", lead = lead);
    };
    if support.yuv444.is_empty() {
        let decode = if support.decode_yuv444.is_empty() {
            String::new()
        } else {
            t!(
                "host-chroma-as-guest",
                valor = join_codecs(support.decode_yuv444.iter().map(ToString::to_string))
            )
        };
        return t!("host-chroma-not-available", lead = lead, decode = decode);
    }
    let with = join_codecs(support.yuv444.iter().map(|(_, label)| label.clone()));
    match codec {
        Some(codec) if !support.yuv444.iter().any(|(c, _)| *c == codec) => t!(
            "host-chroma-not-with-this-codec",
            lead = lead,
            codec = codec,
            valor = with
        ),
        _ => t!("host-chroma-available-with", lead = lead, valor = with),
    }
}

pub fn hdr_hint(app: &App) -> String {
    hdr_hint_for(
        app.video_support.as_ref(),
        codec_of(app.settings.video.codec),
    )
}

pub fn hdr_hint_for(
    support: Option<&crate::ui::app::VideoSupport>,
    codec: Option<coroom_session::codec::Codec>,
) -> String {
    let Some(support) = support else {
        return t!("host-hdr-checking").to_owned();
    };
    let share = if support.hdr10.is_empty() {
        t!("host-hdr-not-available").to_owned()
    } else {
        let with = join_codecs(support.hdr10.iter().map(|(_, label)| label.clone()));
        match codec {
            Some(codec) if !support.hdr10.iter().any(|(c, _)| *c == codec) => {
                t!("host-hdr-not-with-this-codec", codec = codec, valor = with)
            }
            _ => t!("host-hdr-available-with", valor = with),
        }
    };
    let display = match support.hdr_display {
        Some(true) => t!("host-hdr-screen-yes"),
        Some(false) => t!("host-hdr-screen-not"),
        None => t!("host-hdr-screen-maybe"),
    };
    format!("{share} {display}")
}
