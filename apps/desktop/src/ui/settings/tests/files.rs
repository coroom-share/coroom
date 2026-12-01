use super::*;

#[test]
fn settings_round_trip_through_toml() {
    let dir = tempfile::tempdir().expect("directory");
    let path = path_in(dir.path());
    let (fresh, warning) = Settings::load(&path);
    assert_eq!(fresh, Settings::default());
    assert_eq!(warning, None, "no file, no notice");

    let mut settings = Settings::default();
    settings.appearance.theme = ThemeChoice::Dark;
    settings.appearance.accent = "teal".into();
    settings.appearance.motion = MotionChoice::Reduced;
    settings.video.fps = 120;
    settings.video.codec = CodecChoice::Av1;
    settings.video.max_resolution = Resolution::P1440;
    settings.audio.voice_mode = VoiceMode::PushToTalk;
    settings.audio.push_to_talk_key = "CapsLock".into();
    settings.network.force_relay = true;
    settings.network.local_port = 47_000;
    settings.notifications.chat_message = EventSound {
        tone: SoundChoice::File,
        file: Some(PathBuf::from("/home/example/sonidos/tono.ogg")),
    };
    settings.notifications.member_left.tone = SoundChoice::Off;
    settings.notifications.join_request.tone = SoundChoice::Tone(Builtin::Ping);
    settings.notifications.volume = 55;
    settings.input.shortcuts.immersive = 'K';
    settings.video.chroma_444 = true;
    settings.video.hdr = true;
    settings.video.preset = QualityPreset::Custom;
    settings.updates = Updates {
        check: false,
        interval_hours: 168,
        last_check: Some(1_790_000_000),
        auto: false,
    };
    settings.remember_server(ServerEntry {
        url: "https://coroom.example.com".into(),
        fingerprint: Some("ab".repeat(32)),
        tcp_port: Some(8443),
        username: Some("ana".into()),
    });
    settings.remember_peer(KnownPeer {
        name: "Bea".into(),
        fingerprint: "cd".repeat(32),
        safety_number: "12345 67890".into(),
    });
    settings.audio.set_voice_volume("Carla", 60);
    settings.save(&path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    assert!(text.contains("theme = \"dark\""), "{text}");
    assert!(text.contains("motion = \"reduced\""), "{text}");
    assert!(
        text.contains("file = \"/home/example/sonidos/tono.ogg\""),
        "{text}"
    );
    assert!(
        text.contains("[notifications.member_left]\ntone = \"off\""),
        "{text}"
    );
    assert!(text.contains("tone = \"ping\""), "{text}");
    assert!(
        !text.contains("chat_sound"),
        "the old keys are not written: {text}"
    );
    assert!(!temporary_path(&path).exists(), "no temporary files");
    let (loaded, warning) = Settings::load(&path);
    assert_eq!(warning, None);
    assert_eq!(loaded, settings);
}

#[test]
fn the_motion_choice_defaults_to_the_system() {
    let dir = tempfile::tempdir().expect("directory");
    let path = path_in(dir.path());
    std::fs::write(&path, "[appearance]\ntheme = \"dark\"\naccent = \"teal\"\n").expect("write");
    let (loaded, warning) = Settings::load(&path);
    assert_eq!(warning, None);
    assert_eq!(loaded.appearance.theme, ThemeChoice::Dark);
    assert_eq!(loaded.appearance.motion, MotionChoice::System);
    for choice in [
        MotionChoice::Full,
        MotionChoice::Reduced,
        MotionChoice::System,
    ] {
        let mut settings = loaded.clone();
        settings.appearance.motion = choice;
        settings.save(&path).expect("save");
        assert_eq!(Settings::load(&path).0.appearance.motion, choice);
    }
}

#[test]
fn the_motion_choice_combines_with_the_system() {
    let kde_slow = Motion::new(false, 2.0);
    let reduced = Motion::REDUCED;
    assert_eq!(MotionChoice::System.apply(Motion::FULL), Motion::FULL);
    assert_eq!(MotionChoice::System.apply(reduced), reduced);
    assert_eq!(MotionChoice::System.apply(Motion::OFF), Motion::OFF);
    assert_eq!(
        MotionChoice::Reduced.apply(kde_slow),
        Motion::new(true, 2.0)
    );
    assert!(MotionChoice::Reduced.apply(Motion::FULL).is_reduced());
    assert_eq!(MotionChoice::Full.apply(reduced), Motion::FULL);
    assert_eq!(MotionChoice::Full.apply(kde_slow), kde_slow);
    assert_eq!(MotionChoice::Full.apply(Motion::OFF), Motion::FULL);
}

#[test]
fn the_save_temporary_is_unique_per_process_and_cleaned_up() {
    let dir = tempfile::tempdir().expect("directory");
    let path = path_in(dir.path());
    let temporary = temporary_path(&path);
    assert_eq!(temporary.parent(), path.parent());
    assert_ne!(temporary, path);
    assert_eq!(
        temporary.extension().and_then(|ext| ext.to_str()),
        Some("tmp")
    );
    let name = temporary
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        name.contains(&std::process::id().to_string()),
        "{name} carries the pid"
    );
    std::fs::write(path.with_extension("toml.1.tmp"), "roto").expect("write");
    Settings::default().save(&path).expect("save");
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .expect("list")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert_eq!(left, ["settings.toml.1.tmp"]);
    assert!(!temporary.exists());
}

#[test]
fn partial_and_broken_files_fall_back_to_defaults() {
    let dir = tempfile::tempdir().expect("directory");
    let path = path_in(dir.path());
    std::fs::write(&path, "[video]\nfps = 30\nfuturo = 1\n").expect("write");
    let (loaded, warning) = Settings::load(&path);
    assert_eq!(warning, None, "what is unknown is ignored");
    assert_eq!(loaded.video.fps, 30);
    assert_eq!(loaded.audio, Audio::default());

    std::fs::write(&path, "[video]\nfps = 47\n").expect("write");
    assert_eq!(Settings::load(&path).0.video.fps, 60, "fps out of range");
    std::fs::write(&path, "[updates]\ninterval_hours = 5\n").expect("write");
    let loaded = Settings::load(&path).0;
    assert_eq!(
        loaded.updates.interval_hours, 24,
        "interval outside the options"
    );
    assert!(loaded.updates.check, "checked by default");
    assert!(
        loaded.updates.auto,
        "without the field (old settings), it updates by itself"
    );
    std::fs::write(&path, "[audio]\nvoice = false\n").expect("write");
    let loaded = Settings::load(&path).0;
    assert!(
        loaded.audio.host_voice,
        "without the field (old settings), the host shares the microphone"
    );
    assert!(!loaded.audio.voice);

    std::fs::write(&path, "this is not TOML = = =").expect("write");
    let (loaded, warning) = Settings::load(&path);
    assert_eq!(loaded, Settings::default());
    let warning = warning.expect("a notice");
    assert!(warning.contains("the defaults"), "{warning}");
    let file = path.display().to_string();
    assert!(
        !warning.contains(&file),
        "no file path on screen: {warning}"
    );
    assert!(
        !warning.contains("TOML"),
        "the parser message stays in the log: {warning}"
    );
    assert!(
        warning.contains(&crate::logging::log_path().display().to_string()),
        "{warning}"
    );
}
