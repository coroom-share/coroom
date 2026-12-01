use super::*;

#[test]
fn notification_tones_are_chosen_picked_and_tested() {
    let mut app = open(SettingsPage::Notifications);
    let pick = |option: ToneOption| choice(option, "");
    let joined = SoundEvent::MemberJoined;
    let effects = app.update(Message::Settings(Msg::Tone(
        joined,
        pick(ToneOption::Tone(Builtin::Ping)),
    )));
    assert_eq!(
        effects,
        [Effect::Sound(joined)],
        "it plays so it can be heard"
    );
    assert_eq!(
        app.settings.notifications.member_joined.tone,
        SoundChoice::Tone(Builtin::Ping)
    );
    assert!(
        app.update(Message::Settings(Msg::Tone(joined, pick(ToneOption::Off))))
            .is_empty()
    );
    assert!(!app.settings.notifications.member_joined.is_on());
    assert!(
        app.update(Message::Settings(Msg::Tone(joined, pick(ToneOption::File))))
            .is_empty(),
        "without a chosen file, \"file\" does nothing"
    );
    assert_eq!(
        app.settings.notifications.member_joined.tone,
        SoundChoice::Off
    );

    let chat = SoundEvent::ChatMessage;
    assert_eq!(
        app.update(Message::Settings(Msg::Tone(chat, pick(ToneOption::Pick)))),
        [Effect::PickSound(chat)]
    );
    assert_eq!(app.settings_page.sound_picking, Some(chat));
    assert!(
        app.update(Message::Settings(Msg::Tone(joined, pick(ToneOption::Pick))))
            .is_empty(),
        "with the picker open no other opens"
    );
    assert!(
        app.update(Message::Settings(Msg::SoundPicked(chat, Ok(None))))
            .is_empty()
    );
    assert_eq!(app.settings_page.sound_picking, None);
    assert_eq!(
        app.settings.notifications.chat_message.tone,
        SoundChoice::Tone(Builtin::Chime)
    );
    let dir = tempfile::tempdir().expect("directory");
    let missing = dir.path().join("missing.wav");
    let checked = crate::ui::sound::checked(Ok(Some(missing)));
    assert!(checked.is_err(), "{checked:?}");
    assert!(
        app.update(Message::Settings(Msg::SoundPicked(chat, checked)))
            .is_empty()
    );
    assert!(matches!(&app.settings_page.sound_error, Some((at, _)) if *at == chat));
    assert_eq!(app.settings.notifications.chat_message.file, None);
    app.update(Message::Settings(Msg::SoundPicked(
        chat,
        crate::ui::sound::checked(Err("no portal".into())),
    )));
    assert!(
        app.settings_page
            .sound_error
            .as_ref()
            .is_some_and(|(_, error)| !error.contains("no portal")
                && error.contains(&crate::logging::log_path().display().to_string()))
    );
    let tone = dir.path().join("tone.wav");
    std::fs::write(&tone, Builtin::Bells.wav()).expect("write");
    assert_eq!(
        app.update(Message::Settings(Msg::SoundPicked(
            chat,
            Ok(Some(tone.clone()))
        ))),
        [Effect::Sound(chat)]
    );
    assert_eq!(app.settings_page.sound_error, None);
    assert_eq!(
        app.settings.notifications.chat_message.tone,
        SoundChoice::File
    );
    assert_eq!(
        app.settings.notifications.chat_message.file.as_deref(),
        Some(tone.as_path())
    );
    app.update(Message::Settings(Msg::Tone(
        chat,
        pick(ToneOption::Tone(Builtin::Chime)),
    )));
    assert!(app.settings.notifications.chat_message.file.is_some());
    app.update(Message::Settings(Msg::Tone(chat, pick(ToneOption::File))));
    assert_eq!(
        app.settings.notifications.chat_message.tone,
        SoundChoice::File
    );
    assert_eq!(
        app.update(Message::Settings(Msg::TestSound(chat))),
        [Effect::Sound(chat)]
    );
    assert!(
        app.update(Message::Settings(Msg::NotificationVolume(130)))
            .is_empty()
    );
    assert_eq!(app.settings.notifications.volume, 100, "como mucho 100 %");
    assert_eq!(
        app.update(Message::Settings(Msg::NotificationVolumeDone)),
        [Effect::Sound(SoundEvent::MemberLeft)],
        "the first with a sound (someone joins is on \"None\")"
    );
    app.now += Duration::from_secs(5);
    let effects = app.update(Message::Tick);
    assert!(effects.contains(&Effect::SaveSettings), "{effects:?}");
}

#[test]
fn a_picked_tone_is_not_read_on_the_ui_thread() {
    let mut app = open(SettingsPage::Notifications);
    let chat = SoundEvent::ChatMessage;
    app.update(Message::Settings(Msg::Tone(
        chat,
        choice(ToneOption::Pick, ""),
    )));
    let unread = PathBuf::from("/nonexistent/coroom/tono.wav");
    assert_eq!(
        app.update(Message::Settings(Msg::SoundPicked(
            chat,
            Ok(Some(unread.clone()))
        ))),
        [Effect::Sound(chat)]
    );
    assert_eq!(
        app.settings.notifications.chat_message.file.as_deref(),
        Some(unread.as_path())
    );
}

#[test]
fn every_notification_offers_every_tone() {
    for event in SoundEvent::ALL {
        let options = tone_options(event, None);
        assert_eq!(options[0].value, ToneOption::Tone(event.default_tone()));
        assert_eq!(options.len(), Builtin::ALL.len() + 2);
        assert_eq!(options.last().map(|o| o.value), Some(ToneOption::Pick));
        let with_file = tone_options(event, Some(std::path::Path::new("/home/example/tono.ogg")));
        assert!(
            with_file
                .iter()
                .any(|o| o.value == ToneOption::File && o.label == "tono.ogg")
        );
    }
}
