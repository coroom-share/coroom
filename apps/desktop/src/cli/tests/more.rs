use super::*;

#[test]
fn host_and_join_parse_the_contract_options() {
    let cli = Cli::try_parse_from([
        "coroom",
        "host",
        "--server",
        "https://coroom.example.com",
        "--source",
        "synthetic",
        "--force-relay",
        "--trust-fingerprint",
        "ab",
        "--dev-token",
        "change-me",
        "--width",
        "640",
        "--height",
        "360",
        "--fps",
        "30",
        "--headless",
        "--frames",
        "90",
    ])
    .expect("host");
    let Some(Command::Host(args)) = cli.command else {
        panic!("expected host");
    };
    let options = args.options().expect("options");
    assert_eq!(options.source, Source::Synthetic);
    assert!(options.net.force_relay && options.net.headless);
    assert!(
        options.net.port_mapping,
        "the port is opened unless told otherwise"
    );
    assert_eq!(options.net.dev_token.as_deref(), Some("change-me"));
    assert_eq!((options.video.width, options.video.fps), (640, 30));
    assert_eq!(options.video.frames, Some(90));
    assert_eq!(
        (options.codec, options.encoder),
        (None, None),
        "auto by default"
    );

    let cli = Cli::try_parse_from([
        "coroom",
        "host",
        "--server",
        "https://coroom.example.com",
        "--codec",
        "av1",
        "--encoder",
        "nvenc",
    ])
    .expect("host with a codec");
    let Some(Command::Host(args)) = cli.command else {
        panic!("expected host");
    };
    let options = args.options().expect("options");
    assert_eq!(options.codec, Some(Codec::Av1));
    assert_eq!(options.encoder, Some(Backend::Nvenc));

    let cli = Cli::try_parse_from([
        "coroom",
        "join",
        "--server",
        "https://coroom.example.com",
        "abc234",
        "--headless",
        "--json",
    ])
    .expect("join");
    let Some(Command::Join(args)) = cli.command else {
        panic!("expected join");
    };
    let options = args.options();
    assert_eq!(options.code, "ABC234");
    assert_eq!(options.frames, Some(600), "no window, 600 by default");
    assert_eq!(options.decoder, None);
    assert!(!options.net.force_relay);
    let cli = Cli::try_parse_from(["coroom", "join", "--no-port-mapping", "ABC234"])
        .expect("join without opening the port");
    let Some(Command::Join(args)) = cli.command else {
        panic!("expected join");
    };
    assert!(!args.options().net.port_mapping);

    let cli = Cli::try_parse_from(["coroom", "join", "--first"]).expect("join without a code");
    let Some(Command::Join(args)) = cli.command else {
        panic!("expected join");
    };
    let options = args.options();
    assert!(options.code.is_empty() && options.first_invitation);
    assert_eq!(options.net.server, None);
}

#[test]
fn account_commands_parse() {
    let cli = Cli::try_parse_from([
        "coroom",
        "login",
        "--server",
        "https://coroom.example.com",
        "--invitation",
        "ABCD-EFGH-JKLM",
        "--user",
        "ana",
        "--password-stdin",
        "--headless",
    ])
    .expect("login");
    let Some(Command::Login(args)) = cli.command else {
        panic!("expected login");
    };
    assert_eq!(args.invitation.as_deref(), Some("ABCD-EFGH-JKLM"));
    assert!(args.password_stdin && args.account.headless);
    let cli = Cli::try_parse_from([
        "coroom",
        "friends",
        "add",
        "bea",
        "--server",
        "https://coroom.example.com",
    ])
    .expect("friends add");
    assert!(matches!(
        cli.command,
        Some(Command::Friends { action: FriendsCommand::Add(FriendArgs { ref name, .. }) }) if name == "bea"
    ));
    assert!(Cli::try_parse_from(["coroom", "friends", "list"]).is_ok());
    for action in ["accept", "remove"] {
        assert!(Cli::try_parse_from(["coroom", "friends", action, "bea"]).is_ok());
        assert!(Cli::try_parse_from(["coroom", "friends", action]).is_err());
    }
    assert!(Cli::try_parse_from(["coroom", "whoami"]).is_ok());
    assert!(
        Cli::try_parse_from(["coroom", "logout", "--server", "https://coroom.example.com"]).is_ok()
    );
    let cli = Cli::try_parse_from(["coroom", "invite", "bea", "--code", "abc234"]).expect("invite");
    assert!(
        matches!(cli.command, Some(Command::Invite(InviteArgs { ref code, .. })) if code == "abc234")
    );
    assert!(
        Cli::try_parse_from(["coroom", "invite", "bea"]).is_err(),
        "--code is missing"
    );
    let cli = Cli::try_parse_from(["coroom", "host", "--invite", "bea", "--invite", "carla"])
        .expect("host with invitations");
    let Some(Command::Host(args)) = cli.command else {
        panic!("expected host");
    };
    assert_eq!(args.options().expect("options").invites, ["bea", "carla"]);
}

mod extra;
