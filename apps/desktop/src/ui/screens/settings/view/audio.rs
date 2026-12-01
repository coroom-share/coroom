use super::*;
use iced_widget::column;

pub(in crate::ui::screens::settings) fn audio(app: &App) -> Element<'_, Message> {
    let audio = &app.settings.audio;
    let state = &app.settings_page;
    let devices: Vec<AudioDevice> = state.audio_devices.loaded().cloned().unwrap_or_default();
    let speakers = device_choices(&devices, false, &audio.speaker);
    let speaker = speakers.iter().find(|c| c.value == audio.speaker).cloned();
    let mics = device_choices(&devices, true, &audio.microphone);
    let mic = mics.iter().find(|c| c.value == audio.microphone).cloned();
    let mut device_rows = vec![
        setting(
            t!("settings-output"),
            Some(help(t!("settings-output-help"))),
            Some(Applies::Now),
            ui::select_fixed(
                speakers,
                speaker,
                |c| on(Msg::Speaker(c)),
                DEVICE_SELECT_WIDTH,
            ),
        ),
        setting(
            t!("settings-microphone"),
            Some(help(t!("settings-microphone-help"))),
            Some(Applies::Now),
            ui::select_fixed(mics, mic, |c| on(Msg::Microphone(c)), DEVICE_SELECT_WIDTH),
        ),
    ];
    if let Load::Failed(err) = &state.audio_devices {
        device_rows.push(
            container(ui::banner(
                Tone::Warning,
                t!("settings-could-not-list-devices", err = err),
                None,
            ))
            .padding(Padding::from([8.0, 12.0]))
            .into(),
        );
    }
    let ptt_on = audio.voice_mode == VoiceMode::PushToTalk;
    let mic_letter = app.settings.input.shortcuts.mic.to_string();
    let voice_rows = vec![
        setting(
            t!("settings-volume-your-voice"),
            Some(help(t!(
                "settings-volume-your-voice-help",
                normal = DEFAULT_VOICE_VOLUME,
                max = MAX_VOICE_VOLUME
            ))),
            Some(Applies::Now),
            container(ui::slider(
                0..=MAX_VOICE_VOLUME,
                audio.mic_volume,
                5,
                DEFAULT_VOICE_VOLUME,
                Some(Icon::Mic),
                t!("settings-percent", percent = audio.mic_volume),
                SliderClass::Accent,
                |value| on(Msg::MicVolume(value)),
                Some(on(Msg::MicVolumeDone)),
            ))
            .width(Length::Fixed(DEVICE_SELECT_WIDTH)),
        ),
        mic_test_row(app),
        setting(
            t!("settings-suppression-noise"),
            Some(help(t!("settings-suppression-noise-help"))),
            Some(Applies::NextRoom),
            ui::switch(
                audio.noise_suppression,
                Some(|on_off| on(Msg::NoiseSuppression(on_off))),
            ),
        ),
        setting(
            t!("settings-push-to-talk"),
            Some(help(t!(
                "settings-push-to-talk-help",
                key = audio.push_to_talk_key.as_str(),
                letter = mic_letter
            ))),
            Some(Applies::OnJoin),
            ui::switch(ptt_on, Some(|on_off| on(Msg::PushToTalk(on_off)))),
        ),
        setting(
            t!("settings-share-my-microphone"),
            Some(help(t!("settings-share-my-microphone-help"))),
            Some(Applies::NextRoom),
            ui::switch(audio.host_voice, Some(|on_off| on(Msg::HostVoice(on_off)))),
        ),
    ];
    let game = audio.game_volume;
    let game_row = setting(
        t!("settings-volume-game"),
        Some(help(t!(
            "settings-volume-game-help",
            normal = DEFAULT_VOICE_VOLUME,
            max = MAX_VOICE_VOLUME
        ))),
        Some(Applies::Now),
        container(ui::slider(
            0..=MAX_VOICE_VOLUME,
            game,
            5,
            DEFAULT_VOICE_VOLUME,
            Some(if game == 0 {
                Icon::VolumeOff
            } else {
                Icon::Volume
            }),
            t!("settings-percent", percent = game),
            if game == 0 {
                SliderClass::AccentMuted
            } else {
                SliderClass::Accent
            },
            |value| on(Msg::GameVolume(value)),
            Some(on(Msg::GameVolumeDone)),
        ))
        .width(Length::Fixed(DEVICE_SELECT_WIDTH)),
    );
    groups(vec![
        ui::section_with(
            t!("settings-devices"),
            None,
            Some(devices_freshness(app)),
            device_rows,
        ),
        ui::section(t!("settings-your-voice"), None, voice_rows),
        ui::section(t!("settings-audio-game"), None, vec![game_row]),
    ])
}

pub(in crate::ui::screens::settings) fn mic_test_row(app: &App) -> Element<'_, Message> {
    let state = &app.settings_page;
    let running = state.mic_test.is_some();
    let start = || {
        ui::button_with(
            Kind::Normal,
            t!("settings-try"),
            Some(Icon::Mic),
            Some(on(Msg::MicTest(true))),
        )
    };
    let stop = || {
        ui::button_with(
            Kind::Normal,
            t!("settings-stop-test"),
            Some(Icon::Pause),
            Some(on(Msg::MicTest(false))),
        )
    };
    let button = ui::reserve(
        [start().into(), stop().into()],
        Some(if running { stop() } else { start() }.into()),
    );
    let level = state.mic_test.unwrap_or(0.0);
    let meter = progress_bar(0.0..=1.0, level)
        .length(Length::Fill)
        .girth(Length::Fixed(METER_GIRTH))
        .class(ProgressClass::Tone(if level > 0.9 {
            Tone::Warning
        } else {
            Tone::Success
        }));
    let in_room = room_open(app);
    let hear = row![
        ui::secondary(t!("settings-hear-you")),
        ui::switch(
            state.mic_test_hear && !in_room,
            (!in_room).then_some(|on_off| on(Msg::MicTestHear(on_off)))
        ),
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center);
    let mut below = column![help(t!("settings-try-microphone-help"))].spacing(2);
    if in_room {
        below = below.push(note(t!("settings-hear-you-with-room-open")));
    }
    if let Some(err) = &state.mic_test_error {
        below = below.push(help_error(err.as_str()));
    }
    setting(
        t!("settings-try-microphone"),
        Some(below.into()),
        None,
        column![
            row![button, ui::fill(), hear].align_y(Alignment::Center),
            meter
        ]
        .spacing(space::XS)
        .width(Length::Fixed(DEVICE_SELECT_WIDTH)),
    )
}

pub(in crate::ui::screens::settings) const DEVICE_SELECT_WIDTH: f32 = 280.0;

pub(in crate::ui::screens::settings) const METER_GIRTH: f32 = 8.0;
