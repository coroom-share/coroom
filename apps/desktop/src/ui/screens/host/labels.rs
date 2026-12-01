use super::*;

pub(super) fn resolution_short(resolution: Resolution) -> String {
    match resolution {
        Resolution::P2160 => t!("host-native").to_owned(),
        other => format!("{}p", other.size().1),
    }
}

pub fn resolution_label(resolution: Resolution) -> String {
    match resolution {
        Resolution::P2160 => t!("host-native-until-4k").to_owned(),
        other => {
            let (width, height) = other.size();
            format!("{height}p ({width} × {height})")
        }
    }
}

pub(super) fn encoding_phrase(video: &Video) -> String {
    let codec = codec_choices()
        .into_iter()
        .find(|c| c.value == video.codec)
        .map_or_else(|| t!("host-automatic").to_owned(), |c| c.label);
    format!(
        "{} · {} · {codec}",
        resolution_short(video.max_resolution),
        t!("host-fps", fps = video.fps)
    )
}

pub(super) fn video_spec(video: &Video) -> String {
    let mut parts = vec![
        resolution_short(video.max_resolution),
        t!("host-fps", fps = video.fps),
    ];
    if video.chroma_444 {
        parts.push("4:4:4".to_owned());
    }
    if video.hdr {
        parts.push("HDR".to_owned());
    }
    parts.join(" · ")
}

pub fn preset_name(preset: QualityPreset) -> &'static str {
    match preset {
        QualityPreset::MinLatency => t!("host-profile-min-latency"),
        QualityPreset::Balanced => t!("host-profile-balanced"),
        QualityPreset::MaxQuality => t!("host-profile-max-quality"),
        QualityPreset::Custom => t!("host-profile-custom"),
    }
}

pub fn preset_short(preset: QualityPreset) -> &'static str {
    match preset {
        QualityPreset::MinLatency => t!("host-profile-min-latency-short"),
        QualityPreset::Balanced => t!("host-profile-balanced"),
        QualityPreset::MaxQuality => t!("host-profile-max-quality-short"),
        QualityPreset::Custom => t!("host-profile-custom"),
    }
}

pub fn preset_help(preset: QualityPreset) -> &'static str {
    match preset {
        QualityPreset::MinLatency => t!("host-profile-min-latency-help"),
        QualityPreset::Balanced => t!("host-profile-balanced-help"),
        QualityPreset::MaxQuality => t!("host-profile-max-quality-help"),
        QualityPreset::Custom => t!("host-profile-custom-help"),
    }
}

pub(super) fn preset_icon(preset: QualityPreset) -> Icon {
    match preset {
        QualityPreset::MinLatency => Icon::Zap,
        QualityPreset::Balanced => Icon::Gauge,
        QualityPreset::MaxQuality => Icon::Image,
        QualityPreset::Custom => Icon::Sliders,
    }
}

pub(super) fn option_name(option: VideoOption) -> &'static str {
    match option {
        VideoOption::Resolution => t!("host-option-resolution"),
        VideoOption::Fps => t!("host-option-fps"),
        VideoOption::Codec => t!("host-option-codec"),
        VideoOption::Chroma444 => "4:4:4",
        VideoOption::Hdr => "HDR",
    }
}

pub(super) fn when_summary() -> String {
    const ALL: [VideoOption; 5] = [
        VideoOption::Codec,
        VideoOption::Resolution,
        VideoOption::Fps,
        VideoOption::Chroma444,
        VideoOption::Hdr,
    ];
    [When::Live, When::NextRoom]
        .into_iter()
        .filter_map(|when| {
            let names: Vec<String> = ALL
                .into_iter()
                .filter(|option| Video::when(*option) == when)
                .map(|option| option_name(option).to_owned())
                .collect();
            (!names.is_empty()).then(|| {
                t!(
                    "host-when-group",
                    when = applies(when).label(),
                    valor = join_names(&names)
                )
            })
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

pub(super) fn applies(when: When) -> Applies {
    match when {
        When::Live => Applies::Now,
        When::NextRoom => Applies::NextRoom,
    }
}
