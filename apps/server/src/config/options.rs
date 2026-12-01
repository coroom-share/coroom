use std::net::SocketAddr;
use std::path::PathBuf;

use clap::builder::BoolishValueParser;
use clap::{ArgAction, Parser};

use super::{Registration, SOURCE_URL, ServerCommand, TlsMode};

#[derive(Debug, Clone, Parser)]
#[command(
    name = "coroom-server",
    version,
    about = "Self-hosted coroom server: HTTP/3, signaling and relay over UDP; HTTP/2 with TLS over TCP.",
    long_about = None,
    disable_help_subcommand = true
)]
pub struct Config {
    #[command(subcommand)]
    pub command: Option<ServerCommand>,

    #[arg(
        long,
        env = "COROOM_BIND_UDP",
        default_value = "[::]:4433",
        value_name = "ADDRESS",
        help = "UDP address of HTTP/3, signaling and the relay"
    )]
    pub bind_udp: SocketAddr,

    #[arg(
        long,
        env = "COROOM_BIND_TCP",
        default_value = "[::]:8443",
        value_name = "ADDRESS",
        help = "TCP address of HTTP/2 and HTTP/1.1 with TLS"
    )]
    pub bind_tcp: SocketAddr,

    #[arg(
        long,
        env = "COROOM_TCP_PLAIN",
        default_value_t = false,
        action = ArgAction::Set,
        value_parser = BoolishValueParser::new(),
        value_name = "BOOL",
        help = "Development only: TCP without TLS"
    )]
    pub tcp_plain: bool,

    #[arg(
        long,
        env = "COROOM_PUBLIC_HOST",
        default_value = "localhost",
        value_name = "HOST",
        help = "Public server name (the one in the certificate and in the clients' URL)"
    )]
    pub public_host: String,

    #[arg(
        long,
        env = "COROOM_SOURCE_URL",
        default_value = SOURCE_URL,
        value_name = "URL",
        help = "Source code URL of this server, published in /version and /admin (AGPL §13)"
    )]
    pub source_url: String,

    #[arg(
        long,
        env = "COROOM_PUBLIC_UDP_PORT",
        default_value_t = 443,
        value_name = "PORT",
        help = "Public UDP port, the one in Alt-Svc and the self-check; 0 = the local one"
    )]
    pub public_udp_port: u16,

    #[arg(
        long,
        env = "COROOM_PUBLIC_TCP_PORT",
        default_value_t = 443,
        value_name = "PORT",
        help = "Public TCP port (administration settings); 0 = the local one"
    )]
    pub public_tcp_port: u16,

    #[arg(
        long,
        env = "COROOM_TLS_MODE",
        value_enum,
        default_value_t = TlsMode::SelfSigned,
        value_name = "MODE",
        help = "TLS certificate: files (the operator's certificate) or self-signed"
    )]
    pub tls_mode: TlsMode,

    #[arg(
        long,
        env = "COROOM_TLS_CERT",
        value_name = "FILE",
        help = "PEM certificate (full chain) for the files mode"
    )]
    pub tls_cert: Option<PathBuf>,

    #[arg(
        long,
        env = "COROOM_TLS_KEY",
        value_name = "FILE",
        help = "PEM private key for the files mode"
    )]
    pub tls_key: Option<PathBuf>,

    #[arg(
        long,
        env = "COROOM_DATA_DIR",
        default_value = "./data",
        value_name = "DIRECTORY",
        help = "Data directory (coroom.db, self-signed certificate)"
    )]
    pub data_dir: PathBuf,

    #[arg(
        long,
        env = "COROOM_DEV_TOKEN",
        value_name = "TOKEN",
        hide_env_values = true,
        help = "Development only: signaling also accepts this token, without an account"
    )]
    pub dev_token: Option<String>,

    #[arg(
        long,
        env = "COROOM_REGISTRATION",
        value_enum,
        default_value_t = Registration::Invite,
        value_name = "MODE",
        help = "User sign-up: admin (only the administrator) or invite (also with invitation codes)"
    )]
    pub registration: Registration,

    #[arg(
        long,
        env = "COROOM_MAX_GUESTS_PER_ROOM",
        default_value_t = 8,
        value_name = "N",
        help = "Maximum guests per room"
    )]
    pub max_guests_per_room: u32,

    #[arg(
        long,
        env = "COROOM_RELAY_ENABLED",
        default_value_t = true,
        action = ArgAction::Set,
        value_parser = BoolishValueParser::new(),
        value_name = "BOOL",
        help = "Media relay enabled"
    )]
    pub relay_enabled: bool,

    #[arg(
        long,
        env = "COROOM_RELAY_QUOTA_GB_PER_MONTH",
        default_value_t = 0.0,
        value_name = "GB",
        help = "Monthly relay quota per host in GB (10^9 bytes; decimals allowed); 0 = no limit"
    )]
    pub relay_quota_gb_per_month: f64,

    #[arg(
        long,
        env = "COROOM_RELAY_MAX_KBPS",
        default_value_t = 0,
        value_name = "KBIT/S",
        help = "Maximum bitrate per guest and direction in the relay (the excess is dropped); \
                0 = no limit"
    )]
    pub relay_max_kbps: u32,
}
