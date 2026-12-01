use super::*;

#[test]
fn the_old_chat_sound_moves_to_notifications() {
    let load =
        |text: &str| -> Settings { toml::from_str::<Settings>(text).expect("read").sanitized() };
    let off = load("[room]\nchat_sound = false\nchat_bubbles = false\n");
    assert_eq!(off.notifications.chat_message.tone, SoundChoice::Off);
    assert!(!off.room.chat_bubbles, "the rest of the room is kept");
    assert_eq!(
        off.notifications.member_joined,
        Notifications::default().member_joined,
        "the new notices, with their tone"
    );

    let custom = load("[room]\nchat_sound = true\nchat_sound_file = \"/home/example/tono.ogg\"\n");
    assert_eq!(custom.notifications.chat_message.tone, SoundChoice::File);
    assert_eq!(
        custom.notifications.chat_message.file.as_deref(),
        Some(Path::new("/home/example/tono.ogg"))
    );
    let both = load("[room]\nchat_sound = false\nchat_sound_file = \"/home/example/tono.ogg\"\n");
    assert_eq!(both.notifications.chat_message.tone, SoundChoice::Off);
    assert!(both.notifications.chat_message.file.is_some());

    let untouched = load("[room]\nchat_sound = true\n");
    assert_eq!(
        untouched.notifications.chat_message,
        EventSound::tone(Builtin::Chime)
    );
    assert_eq!(untouched.notifications.volume, DEFAULT_NOTIFICATION_VOLUME);

    let text = toml::to_string_pretty(&custom).expect("write");
    assert!(!text.contains("chat_sound"), "{text}");
    let again: Settings = toml::from_str(&text).expect("read");
    assert_eq!(again.sanitized(), custom, "the migration stays");
}

#[test]
fn a_bad_notification_value_keeps_the_other_settings() {
    let dir = tempfile::tempdir().expect("directory");
    let path = path_in(dir.path());
    std::fs::write(
        &path,
        "[video]\nfps = 30\n\
         [notifications]\nvolume = \"alto\"\n\
         [notifications.invitation]\ntone = \"gong\"\n\
         [notifications.chat_message]\nfile = \"/home/example/tono.ogg\"\n\
         [notifications.member_left]\ntone = 7\n\
         [notifications.join_request]\ntone = \"ping\"\n\
         [notifications.member_joined]\ntone = \"off\"\n",
    )
    .expect("write");
    let (loaded, warning) = Settings::load(&path);
    assert_eq!(warning, None);
    assert_eq!(loaded.video.fps, 30, "what is outside the notices stays");
    let notifications = &loaded.notifications;
    assert_eq!(notifications.volume, DEFAULT_NOTIFICATION_VOLUME);
    assert_eq!(
        notifications.invitation,
        EventSound::tone(SoundEvent::Invitation.default_tone()),
        "a tone that does not exist"
    );
    assert_eq!(
        notifications.chat_message.tone,
        SoundChoice::Tone(SoundEvent::ChatMessage.default_tone()),
        "without \"tone\""
    );
    assert_eq!(
        notifications.chat_message.file.as_deref(),
        Some(Path::new("/home/example/tono.ogg")),
        "the file is remembered"
    );
    assert_eq!(
        notifications.member_left,
        EventSound::tone(SoundEvent::MemberLeft.default_tone())
    );
    assert_eq!(
        notifications.join_request.tone,
        SoundChoice::Tone(Builtin::Ping),
        "the other notices stay as they were"
    );
    assert_eq!(notifications.member_joined.tone, SoundChoice::Off);
    let text = toml::to_string_pretty(&loaded).expect("write");
    assert_eq!(toml::from_str::<Settings>(&text).expect("read"), loaded);
}

#[test]
fn notification_settings_are_sanitized() {
    let edited: Settings = toml::from_str(
        "[notifications]\nvolume = 180\n[notifications.invitation]\ntone = \"file\"\n",
    )
    .expect("read");
    let sane = edited.sanitized();
    assert_eq!(
        sane.notifications.volume, 100,
        "the volume does not go above 100"
    );
    assert_eq!(
        sane.notifications.invitation.tone,
        SoundChoice::Tone(SoundEvent::Invitation.default_tone()),
        "\"file\" without a file goes back to its tone"
    );
    let defaults: BTreeSet<Builtin> = SoundEvent::ALL
        .iter()
        .map(|event| event.default_tone())
        .collect();
    assert_eq!(defaults.len(), SoundEvent::ALL.len());
    assert!(
        SoundEvent::ALL
            .iter()
            .all(|event| Notifications::default().sound(*event).is_on())
    );
    assert!((Notifications::default().gain() - 0.64).abs() < 1e-6);
    let quiet = Notifications {
        volume: 0,
        ..Notifications::default()
    };
    assert_eq!(quiet.gain(), 0.0);
}
