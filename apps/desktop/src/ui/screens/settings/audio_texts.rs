use super::*;

pub(crate) fn audio_error_text(err: &AudioError) -> String {
    match err {
        AudioError::DeviceLost => t!("settings-audio-error-disconnected").to_owned(),
        AudioError::NoSuchDevice(name) => {
            t!("settings-audio-error-not-exists", name = name.as_str())
        }
        AudioError::Stopped => t!("settings-audio-error-stopped").to_owned(),
        AudioError::Unsupported(_) => t!("settings-audio-error-not-available").to_owned(),
        AudioError::Codec(_) => t!("settings-audio-error-codec").to_owned(),
        AudioError::Backend(_) => t!("settings-audio-error-system").to_owned(),
        AudioError::BufferTooSmall { .. } => t!("settings-audio-error-internal").to_owned(),
    }
}

pub(crate) fn audio_issue_text(issue: &AudioIssue) -> String {
    match issue {
        AudioIssue::MicUnavailable(_) => t!("settings-microphone-not-opened").to_owned(),
        AudioIssue::MicLost(_) => t!("settings-microphone-stopped").to_owned(),
        AudioIssue::SpeakerUnavailable(_) => t!("settings-output-not-opened").to_owned(),
        AudioIssue::SpeakerLost(_) => t!("settings-output-stopped").to_owned(),
    }
}

pub(crate) fn device_choices(
    devices: &[AudioDevice],
    input: bool,
    chosen: &Option<String>,
) -> Vec<Choice<Option<String>>> {
    let system = devices
        .iter()
        .find(|device| device.input == input && device.default)
        .map_or_else(
            || t!("settings-the-system-one").to_owned(),
            |device| t!("settings-system-with", name = device.description.as_str()),
        );
    let mut out = vec![choice(None, system)];
    out.extend(
        devices
            .iter()
            .filter(|device| device.input == input)
            .map(|device| choice(Some(device.name.clone()), device.description.clone())),
    );
    if let Some(name) = chosen
        && !out.iter().any(|known| known.value.as_ref() == Some(name))
    {
        out.push(choice(
            Some(name.clone()),
            t!("settings-not-connected", name = name),
        ));
    }
    out
}

pub(super) fn devices_freshness(app: &App) -> Element<'_, Message> {
    let state = &app.settings_page;
    let lead = t!("settings-devices-update");
    let (glyph, class, tip) = match (&state.audio_error, state.audio_updated_at) {
        (Some(_), _) => (
            Icon::Warning,
            SvgClass::Tone(Tone::Warning),
            t!("settings-could-not-update-ready").to_owned(),
        ),
        (None, Some(at)) => (
            Icon::Refresh,
            SvgClass::Secondary,
            t!(
                "settings-updated-ago",
                lead = lead,
                ago = ago_secs(app.now.saturating_duration_since(at).as_secs())
            ),
        ),
        (None, None) => (
            Icon::Refresh,
            SvgClass::Secondary,
            t!("settings-looking-devices", lead = lead),
        ),
    };
    ui::with_tooltip(icon_with(glyph, 16.0, class), tip)
}
