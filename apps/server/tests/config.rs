use std::path::PathBuf;

use clap::{CommandFactory, Parser};
use coroom_server::config::{AdminCommand, Registration, ServerCommand};
use coroom_server::{Config, TlsMode};

#[test]
fn command_is_well_formed() {
    Config::command().debug_assert();
}

#[test]
fn defaults_match_the_contract() {
    if std::env::vars().any(|(name, _)| name.starts_with("COROOM_")) {
        return;
    }
    let config = Config::try_parse_from(["coroom-server"]).expect("configuration");
    assert_eq!(config.command, None);
    assert_eq!(config.bind_udp, "[::]:4433".parse().expect("address"));
    assert_eq!(config.bind_tcp, "[::]:8443".parse().expect("address"));
    assert!(!config.tcp_plain);
    assert_eq!(config.public_host, "localhost");
    assert_eq!((config.public_udp_port, config.public_tcp_port), (443, 443));
    assert_eq!(config.tls_mode, TlsMode::SelfSigned);
    assert_eq!(config.data_dir, PathBuf::from("./data"));
    assert_eq!(config.dev_token, None);
    assert_eq!(config.registration, Registration::Invite);
    assert_eq!(config.max_guests_per_room, 8);
    assert!(config.relay_enabled);
    assert_eq!(config.quota_bytes(), None);
    assert_eq!(config.relay_max_kbps, 0);
}

#[test]
fn optional_settings_parse() {
    let config = Config::try_parse_from([
        "coroom-server",
        "--dev-token",
        "change-me",
        "--max-guests-per-room",
        "3",
        "--registration",
        "admin",
        "--relay-enabled",
        "false",
        "--relay-quota-gb-per-month",
        "0.5",
        "--relay-max-kbps",
        "20000",
        "--tcp-plain",
        "yes",
        "--tls-mode",
        "files",
    ])
    .expect("configuration");
    assert_eq!(config.dev_token.as_deref(), Some("change-me"));
    assert_eq!(config.max_guests_per_room, 3);
    assert_eq!(config.registration, Registration::Admin);
    assert!(!config.relay_enabled);
    assert_eq!(config.quota_bytes(), Some(500_000_000));
    assert_eq!(config.relay_max_kbps, 20_000);
    assert!(config.tcp_plain);
    assert_eq!(config.tls_mode, TlsMode::Files);
}

#[test]
fn subcommands_parse() {
    let config =
        Config::try_parse_from(["coroom-server", "backup", "/tmp/copy.db"]).expect("backup");
    assert_eq!(
        config.command,
        Some(ServerCommand::Backup {
            path: PathBuf::from("/tmp/copy.db")
        })
    );
    let config = Config::try_parse_from([
        "coroom-server",
        "admin",
        "reset-password",
        "--password-stdin",
        "admin",
    ])
    .expect("admin");
    assert_eq!(
        config.command,
        Some(ServerCommand::Admin {
            command: AdminCommand::ResetPassword {
                username: "admin".to_owned(),
                password_stdin: true
            }
        })
    );
    let config = Config::try_parse_from(["coroom-server", "migrate"]).expect("migrate");
    assert_eq!(config.command, Some(ServerCommand::Migrate));
}

#[test]
fn tls_mode_values_are_kebab_case() {
    let config = Config::try_parse_from(["coroom-server", "--tls-mode", "files"]).expect("files");
    assert_eq!(config.tls_mode, TlsMode::Files);
    assert_eq!(TlsMode::SelfSigned.to_string(), "self-signed");
    assert_eq!(TlsMode::Files.to_string(), "files");
}

#[test]
fn help_is_in_english() {
    let help = Config::command().render_help().to_string();
    assert!(
        help.contains("Usage: coroom-server [OPTIONS] [COMMAND]"),
        "{help}"
    );
    assert!(help.contains("Options"), "{help}");
    assert!(help.contains("Commands"), "{help}");
    assert!(help.contains("[env: COROOM_BIND_UDP"), "{help}");
    assert!(help.contains("[default: [::]:4433]"), "{help}");
    for spanish in ["Uso:", "Opciones", "Comandos", "por defecto"] {
        assert!(!help.contains(spanish), "{spanish}: {help}");
    }
}
