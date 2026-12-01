mod options;

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

use clap::{Subcommand, ValueEnum};

pub use options::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TlsMode {
    SelfSigned,
    Files,
}

impl fmt::Display for TlsMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TlsMode::SelfSigned => "self-signed",
            TlsMode::Files => "files",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Registration {
    Admin,
    Invite,
}

impl fmt::Display for Registration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Registration::Admin => "admin",
            Registration::Invite => "invite",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum ServerCommand {
    #[command(about = "Serve HTTP/3, signaling, the relay and TCP (the default without a command)")]
    Serve,
    #[command(about = "Online, consistent copy of the database into PATH (which must not exist)")]
    Backup {
        #[arg(value_name = "PATH", help = "File of the copy")]
        path: PathBuf,
    },
    #[command(about = "Console administration (to recover access)")]
    Admin {
        #[command(subcommand)]
        command: AdminCommand,
    },
    #[command(about = "Apply the database migrations and exit")]
    Migrate,
}

#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum AdminCommand {
    #[command(
        about = "Set a new password for USERNAME (asked on the console without echo) and close \
                 their sessions"
    )]
    ResetPassword {
        #[arg(value_name = "USERNAME", help = "User")]
        username: String,
        #[arg(
            long,
            help = "Read the password from standard input (one line) instead of asking for it"
        )]
        password_stdin: bool,
    },
}

pub const SOURCE_URL: &str = "https://github.com/coroom-share/coroom";

pub const GB: f64 = 1e9;

impl Config {
    pub fn self_signed(bind_udp: SocketAddr, bind_tcp: SocketAddr, data_dir: PathBuf) -> Self {
        Self {
            command: None,
            bind_udp,
            bind_tcp,
            tcp_plain: false,
            public_host: "localhost".to_owned(),
            source_url: SOURCE_URL.to_owned(),
            public_udp_port: 0,
            public_tcp_port: 0,
            tls_mode: TlsMode::SelfSigned,
            tls_cert: None,
            tls_key: None,
            data_dir,
            dev_token: None,
            registration: Registration::Invite,
            max_guests_per_room: 8,
            relay_enabled: true,
            relay_quota_gb_per_month: 0.0,
            relay_max_kbps: 0,
        }
    }

    pub fn quota_bytes(&self) -> Option<u64> {
        (self.relay_quota_gb_per_month > 0.0)
            .then(|| (self.relay_quota_gb_per_month * GB).max(1.0) as u64)
    }

    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join(crate::db::DATABASE_FILE)
    }
}
