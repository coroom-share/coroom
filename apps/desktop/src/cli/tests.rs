use super::*;
use clap::CommandFactory;

#[test]
fn command_is_well_formed() {
    Cli::command().debug_assert();
}

#[test]
fn help_is_in_english() {
    let help = Cli::command().render_help().to_string();
    assert!(
        help.contains("Usage: coroom [OPTIONS]\n       coroom <COMMAND>"),
        "{help}"
    );
    assert!(help.contains("Remote play with friends"), "{help}");
    assert!(help.contains("Print help"), "{help}");
}

#[test]
fn parse_errors_name_the_problem() {
    let err = Cli::try_parse_from(["coroom", "play"]).expect_err("unknown command");
    assert_eq!(err.kind(), clap::error::ErrorKind::InvalidSubcommand);
    let err = Cli::try_parse_from(["coroom", "--fast"]).expect_err("unknown argument");
    assert_eq!(err.kind(), clap::error::ErrorKind::UnknownArgument);
    let help = Cli::try_parse_from(["coroom", "--help"]).expect_err("help comes as Err");
    assert_eq!(help.kind(), clap::error::ErrorKind::DisplayHelp);
}

#[test]
fn doctor_subcommand_parses() {
    let cli = Cli::try_parse_from(["coroom", "doctor"]).expect("doctor");
    assert!(matches!(cli.command, Some(Command::Doctor)));
}

fn probe_options(args: &[&str]) -> ProbeOptions {
    let cli = Cli::try_parse_from(args).expect("probe");
    let Some(Command::Probe(args)) = cli.command else {
        panic!("expected probe");
    };
    args.options()
}

#[test]
fn probe_defaults_follow_the_contract() {
    let window = probe_options(&["coroom", "probe"]);
    assert_eq!(window.source, Source::Synthetic);
    assert_eq!(
        (window.config.width, window.config.height, window.config.fps),
        (1920, 1080, 60)
    );
    assert_eq!(window.config.bitrate_kbps, 10_000);
    assert_eq!(window.config.frames, None, "with a window, until closed");

    let headless = probe_options(&["coroom", "probe", "--headless"]);
    assert_eq!(headless.config.frames, Some(600));

    let custom = probe_options(&[
        "coroom",
        "probe",
        "--source",
        "screen",
        "--width",
        "1280",
        "--height",
        "720",
        "--fps",
        "30",
        "--bitrate-kbps",
        "4000",
        "--frames",
        "0",
        "--headless",
        "--json",
    ]);
    assert_eq!(custom.source, Source::Screen);
    assert_eq!((custom.config.width, custom.config.height), (1280, 720));
    assert_eq!(custom.config.frames, None);
    assert_eq!(
        (custom.codec, custom.encoder, custom.decoder),
        (Codec::H264, None, None),
        "H.264 and automatic backends by default"
    );

    let av1 = probe_options(&[
        "coroom",
        "probe",
        "--codec",
        "av1",
        "--encoder",
        "software",
        "--decoder",
        "d3d12va",
    ]);
    assert_eq!(av1.codec, Codec::Av1);
    assert_eq!(av1.encoder, Some(Backend::Software));
    assert_eq!(av1.decoder, Some(DecoderBackend::D3D12va));
    assert!(Cli::try_parse_from(["coroom", "probe", "--codec", "vp9"]).is_err());
}

mod more;

#[test]
fn check_takes_units_and_lists_them() {
    let cli = Cli::try_parse_from(["coroom", "--check", "host", "room"]).expect("check");
    assert_eq!(cli.check, Some(vec!["host".to_owned(), "room".to_owned()]));
    let cli = Cli::try_parse_from(["coroom", "--check", "--list"]).expect("list");
    assert!(cli.list && cli.check == Some(Vec::new()));
    assert!(Cli::try_parse_from(["coroom", "--list"]).is_err());
    assert!(
        Cli::try_parse_from(["coroom", "--check", "host", "doctor"])
            .is_ok_and(|cli| cli.command.is_none())
    );
}
