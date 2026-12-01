use super::*;

#[test]
fn input_options_parse() {
    let cli = Cli::try_parse_from([
        "coroom",
        "host",
        "--server",
        "https://coroom.example.com",
        "--auto-allow",
        "kbm,pad",
        "--gamepad-to-keys",
    ])
    .expect("host with input");
    let Some(Command::Host(args)) = cli.command else {
        panic!("expected host");
    };
    let options = args.options().expect("options");
    assert!(options.auto_allow.keyboard_mouse && options.auto_allow.gamepad);
    assert!(options.gamepad_to_keys);
    assert!(
        Cli::try_parse_from([
            "coroom",
            "host",
            "--server",
            "https://coroom.example.com",
            "--auto-allow",
            "everything",
        ])
        .is_err()
    );

    let cli = Cli::try_parse_from([
        "coroom",
        "join",
        "--server",
        "https://coroom.example.com",
        "--headless",
        "--input-script",
        "script.json",
        "ABC234",
    ])
    .expect("join with a script");
    let Some(Command::Join(args)) = cli.command else {
        panic!("expected join");
    };
    let options = args.options();
    assert_eq!(options.frames, None, "with a script, until it ends");
    assert_eq!(
        options.input_script.as_deref(),
        Some(std::path::Path::new("script.json"))
    );
    assert!(
        Cli::try_parse_from([
            "coroom",
            "join",
            "--server",
            "https://coroom.example.com",
            "--input-script",
            "script.json",
            "ABC234",
        ])
        .is_err()
    );
}

#[test]
fn audio_options_parse() {
    let host = |extra: &[&str]| {
        let mut args = vec!["coroom", "host", "--server", "https://coroom.example.com"];
        args.extend_from_slice(extra);
        let cli = Cli::try_parse_from(args).expect("host");
        let Some(Command::Host(args)) = cli.command else {
            panic!("expected host");
        };
        args.options()
    };
    let options = host(&[]).expect("default");
    assert_eq!(
        options.audio.game,
        coroom_session::audio::GameCapture::System
    );
    assert!(!options.audio.voice);
    assert!(!options.guests_muted, "by default they join talking");
    assert_eq!(options.audio.frame_ms, 10);
    let options =
        host(&["--audio", "app", "Game", "--voice", "--mic", "Micro"]).expect("app and voice");
    assert_eq!(
        options.audio.game,
        coroom_session::audio::GameCapture::App("Game".into())
    );
    assert!(options.audio.voice);
    assert_eq!(options.audio.mic.as_deref(), Some("Micro"));
    assert!(host(&["--guests-muted"]).expect("callados").guests_muted);
    let options = host(&["--audio", "process", "77", "--audio-frame-ms", "20"]).expect("pid");
    assert_eq!(
        options.audio.game,
        coroom_session::audio::GameCapture::Process(77)
    );
    assert_eq!(options.audio.frame_ms, 20);
    assert_eq!(
        host(&["--audio", "none"]).expect("no audio").audio.game,
        coroom_session::audio::GameCapture::None
    );
    assert!(host(&["--audio", "radio"]).is_err());

    let join = |extra: &[&str]| {
        let mut args = vec!["coroom", "join", "--server", "https://coroom.example.com"];
        args.extend_from_slice(extra);
        args.push("ABC234");
        Cli::try_parse_from(args).map(|cli| match cli.command {
            Some(Command::Join(args)) => args.options(),
            _ => panic!("expected join"),
        })
    };
    let options = join(&[
        "--voice",
        "--ptt",
        "F12",
        "--mute-game",
        "--speaker",
        "Cascos",
    ])
    .expect("join with voice");
    assert!(options.audio.voice && options.audio.mute_game && !options.audio.disabled);
    assert_eq!(options.audio.ptt.as_deref(), Some("F12"));
    assert_eq!(options.audio.speaker.as_deref(), Some("Cascos"));
    assert!(join(&["--ptt", "F12"]).is_err(), "--ptt needs --voice");
    assert!(join(&["--voice", "--ptt", "NoExiste"]).is_err());
    assert!(join(&["--no-audio"]).expect("no audio").audio.disabled);
}

#[test]
fn insecure_no_sframe_exists_only_in_debug_builds() {
    let parsed = Cli::try_parse_from([
        "coroom",
        "join",
        "--server",
        "https://coroom.example.com",
        "--insecure-no-sframe",
        "ABC234",
    ]);
    assert_eq!(parsed.is_ok(), cfg!(debug_assertions));
}

#[test]
fn probe_help_is_in_english() {
    let mut command = Cli::command();
    let help = command
        .find_subcommand_mut("probe")
        .expect("probe")
        .render_help()
        .to_string();
    assert!(help.contains("Usage: probe [OPTIONS]"), "{help}");
    assert!(help.contains("Video source"), "{help}");
    assert!(!help.contains("[default:"), "{help}");
    assert!(!help.contains("[possible values:"), "{help}");

    let err = Cli::try_parse_from(["coroom", "probe", "--fps", "0"]).expect_err("zero fps");
    assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation, "{err}");
}
