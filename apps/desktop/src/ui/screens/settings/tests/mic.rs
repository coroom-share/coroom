use super::*;

fn started(effects: &[Effect]) -> &MicTest {
    match effects {
        [.., Effect::MicTest(Some(test))] => test,
        _ => panic!("no test: {effects:?}"),
    }
}

#[test]
fn the_mic_test_follows_the_volume_and_never_hears_itself_in_a_room() {
    let mut app = open(SettingsPage::Audio);
    app.update(Message::Settings(Msg::MicTestHear(true)));
    let effects = app.update(Message::Settings(Msg::MicTest(true)));
    let test = started(&effects);
    assert!(test.hear && test.gain == 1.0, "{test:?}");
    let effects = app.update(Message::Settings(Msg::MicVolume(50)));
    let test = started(&effects);
    assert!(test.hear && test.gain == 0.5, "{test:?}");
    in_a_room(&mut app);
    let effects = app.update(Message::Event(Event::MicLevel(Ok(0.3))));
    assert!(!started(&effects).hear, "{effects:?}");
    assert!(!app.settings_page.mic_test_hearing);
    assert!(
        app.update(Message::Event(Event::MicLevel(Ok(0.3))))
            .is_empty(),
        "only once"
    );
    assert!(
        app.update(Message::Settings(Msg::MicTestHear(true)))
            .is_empty()
    );
    let effects = app.update(Message::Settings(Msg::MicVolume(80)));
    assert!(!started(&effects).hear);
    app.guest = None;
    let effects = app.update(Message::Settings(Msg::MicVolume(90)));
    assert!(started(&effects).hear);
}

#[test]
fn mic_test_failures_are_explained() {
    use coroom_session::audio::AudioError;
    let mut app = open(SettingsPage::Audio);
    app.update(Message::Settings(Msg::MicTest(true)));
    let effects = app.update(Message::Event(Event::MicLevel(Err(MicTestError::Mic(
        AudioError::NoSuchDevice("Example microphone".into()),
    )))));
    assert_eq!(effects, [Effect::MicTest(None)]);
    assert_eq!(
        app.settings_page.mic_test_error.as_deref(),
        Some(
            "The test stopped because of the microphone: there is no device named \
             “Example microphone”"
        )
    );
    app.update(Message::Settings(Msg::MicTest(true)));
    app.update(Message::Event(Event::MicLevel(Err(MicTestError::Speaker(
        AudioError::DeviceLost,
    )))));
    assert_eq!(
        app.settings_page.mic_test_error.as_deref(),
        Some("The test stopped because of the output: the device is no longer connected")
    );
}

#[test]
fn a_device_that_does_not_open_in_the_room_is_reverted_and_explained() {
    use coroom_session::audio::AudioError;
    let mut app = open(SettingsPage::Audio);
    app.settings.audio.microphone = Some("mic-a".into());
    in_a_room(&mut app);
    let effects = app.update(Message::Settings(Msg::Microphone(choice(
        Some("mic-b".into()),
        "Example microphone",
    ))));
    assert!(
        effects.contains(&Effect::SwitchAudioDevice {
            host: false,
            input: true,
            device: Some("mic-b".into()),
            previous: Some("mic-a".into()),
        }),
        "{effects:?}"
    );
    assert_eq!(app.settings.audio.microphone.as_deref(), Some("mic-b"));
    app.flush_settings();
    app.update(Message::Event(Event::AudioDeviceSwitched {
        input: true,
        device: Some("mic-b".into()),
        previous: Some("mic-a".into()),
        result: Err(DeviceSwitchError::Open(AudioError::DeviceLost)),
    }));
    assert_eq!(app.settings.audio.microphone.as_deref(), Some("mic-a"));
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    let toast = app.toasts.last().expect("toast");
    assert_eq!(toast.tone, Tone::Error);
    assert_eq!(
        toast.text,
        "Couldn’t use that microphone: the device is no longer connected. The previous one is \
         selected again."
    );
    app.update(Message::Settings(Msg::Speaker(choice(
        Some("out-b".into()),
        "Example output",
    ))));
    app.update(Message::Settings(Msg::Speaker(choice(
        Some("out-c".into()),
        "Another example output",
    ))));
    app.update(Message::Event(Event::AudioDeviceSwitched {
        input: false,
        device: Some("out-b".into()),
        previous: None,
        result: Err(DeviceSwitchError::Timeout),
    }));
    assert_eq!(app.settings.audio.speaker.as_deref(), Some("out-c"));
    app.update(Message::Event(Event::AudioDeviceSwitched {
        input: true,
        device: Some("mic-a".into()),
        previous: None,
        result: Err(DeviceSwitchError::NotRunning),
    }));
    assert_eq!(app.settings.audio.microphone.as_deref(), Some("mic-a"));
    assert_eq!(app.toasts.last().expect("toast").tone, Tone::Info);
}

#[test]
fn audio_issues_in_the_room_are_explained() {
    use coroom_session::audio::AudioError;
    assert_eq!(
        audio_issue_text(&AudioIssue::MicLost(AudioError::DeviceLost)),
        "The microphone stopped working: the device is no longer connected. Choose another in \
         Settings or in the room panel so people can keep hearing you."
    );
    let text = audio_issue_text(&AudioIssue::SpeakerUnavailable(AudioError::Backend(
        "no answer".into(),
    )));
    assert!(
        text.contains("the audio system reported an error"),
        "{text}"
    );
    assert!(
        !text.contains("no answer"),
        "the raw error stays in the log: {text}"
    );
    let log = crate::logging::log_path().display().to_string();
    assert!(text.contains(&log), "it says where the log is: {text}");
    for err in [
        AudioError::Unsupported("no PipeWire".into()),
        AudioError::Codec("bad packet".into()),
        AudioError::Backend("no answer".into()),
    ] {
        let text = audio_error_text(&err);
        assert!(
            text.contains(&log) && !text.contains(&err.to_string()),
            "{text}"
        );
    }
}
