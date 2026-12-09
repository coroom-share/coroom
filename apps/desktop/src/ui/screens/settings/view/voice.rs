use super::*;

pub(in crate::ui::screens::settings) fn voice_options(app: &App) -> Vec<Element<'_, Message>> {
    let audio = &app.settings.audio;
    let ptt_on = audio.voice_mode == VoiceMode::PushToTalk;
    let mic_letter = app.settings.input.shortcuts.mic.to_string();
    let mut rows = vec![setting(
        t!("settings-suppression-noise"),
        Some(help(t!("settings-suppression-noise-help"))),
        Some(Applies::NextRoom),
        ui::switch(
            audio.noise_suppression,
            Some(|on_off| on(Msg::NoiseSuppression(on_off))),
        ),
    )];
    if audio.noise_suppression {
        rows.push(setting(
            t!("settings-suppression-quality"),
            Some(help(t!("settings-suppression-quality-help"))),
            Some(Applies::NextRoom),
            ui::segmented(
                NoiseQuality::ALL
                    .into_iter()
                    .map(|quality| {
                        (
                            noise_quality_label(quality).to_owned(),
                            on(Msg::NoiseQuality(quality)),
                            audio.noise_quality == quality,
                        )
                    })
                    .collect(),
            ),
        ));
    }
    rows.extend([
        setting(
            t!("settings-push-to-talk"),
            Some(help(t!(
                "settings-push-to-talk-help",
                key = audio.push_to_talk_key.as_str(),
                letter = mic_letter
            ))),
            Some(Applies::NextRoom),
            ui::switch(ptt_on, Some(|on_off| on(Msg::PushToTalk(on_off)))),
        ),
        setting(
            t!("settings-share-my-microphone"),
            Some(help(t!("settings-share-my-microphone-help"))),
            Some(Applies::NextRoom),
            ui::switch(audio.host_voice, Some(|on_off| on(Msg::HostVoice(on_off)))),
        ),
    ]);
    rows
}

pub(in crate::ui::screens::settings) fn noise_quality_label(quality: NoiseQuality) -> &'static str {
    match quality {
        NoiseQuality::Basic => t!("settings-suppression-basic"),
        NoiseQuality::Standard => t!("settings-suppression-standard"),
        NoiseQuality::Maximum => t!("settings-suppression-maximum"),
    }
}
