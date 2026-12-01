use super::*;

#[derive(Debug, Clone, Args)]
pub(crate) struct AccountArgs {
    #[arg(help = "Server URL (default: the last one you signed in to).")]
    #[arg(long, value_name = "URL")]
    pub(crate) server: Option<String>,

    #[arg(
        help = "SHA-256 fingerprint of the server's self-signed certificate (saved when signing in)."
    )]
    #[arg(long, value_name = "SHA256")]
    pub(crate) trust_fingerprint: Option<String>,

    #[arg(help = "TCP port of the HTTP/2 fallback if it is not the URL's (development servers).")]
    #[arg(long, value_name = "PORT")]
    pub(crate) tcp_port: Option<u16>,

    #[arg(help = "Data directory (identity and credentials; default: the keyring or the user's).")]
    #[arg(long, value_name = "DIR")]
    pub(crate) data_dir: Option<PathBuf>,

    #[arg(help = "No keyring: identity and credentials in the data directory.")]
    #[arg(long)]
    pub(crate) headless: bool,
}

impl AccountArgs {
    pub(crate) fn options(&self) -> AccountOptions {
        AccountOptions {
            server: self.server.clone(),
            trust_fingerprint: self.trust_fingerprint.clone(),
            tcp_port: self.tcp_port,
            data_dir: self.data_dir.clone(),
            headless: self.headless,
        }
    }
}

#[derive(Debug, Args)]
pub(crate) struct LoginArgs {
    #[command(flatten)]
    pub(crate) account: AccountArgs,

    #[arg(
        help = "Invitation code: create the account (asks for name and password) and then sign in."
    )]
    #[arg(long, value_name = "CODE")]
    pub(crate) invitation: Option<String>,

    #[arg(help = "User name (asked for if missing).")]
    #[arg(long, value_name = "NAME")]
    pub(crate) user: Option<String>,

    #[arg(help = "Display name of the new account (with --invitation).")]
    #[arg(long, value_name = "NAME")]
    pub(crate) display_name: Option<String>,

    #[arg(
        help = "Read the password from standard input (one line) instead of asking without echo."
    )]
    #[arg(long)]
    pub(crate) password_stdin: bool,

    #[arg(help = "Name of this device in the account (default: the computer's).")]
    #[arg(long, value_name = "NAME")]
    pub(crate) device_name: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct FriendArgs {
    #[arg(help = "The friend's user name.")]
    #[arg(value_name = "NAME")]
    pub(crate) name: String,

    #[command(flatten)]
    pub(crate) account: AccountArgs,
}

#[derive(Debug, Subcommand)]
pub(crate) enum FriendsCommand {
    #[command(about = "List friends (● online) and pending requests.")]
    List(AccountArgs),
    #[command(about = "Request friendship (if they already asked you, you become friends).")]
    Add(FriendArgs),
    #[command(about = "Accept NAME's friend request.")]
    Accept(FriendArgs),
    #[command(about = "Remove NAME from your friends (or withdraw or decline their request).")]
    Remove(FriendArgs),
}

#[derive(Debug, Args)]
pub(crate) struct InviteArgs {
    #[arg(help = "The friend's user name.")]
    #[arg(value_name = "NAME")]
    pub(crate) name: String,

    #[arg(help = "Your room code.")]
    #[arg(long, value_name = "CODE")]
    pub(crate) code: String,

    #[command(flatten)]
    pub(crate) account: AccountArgs,
}

#[derive(Debug, Args)]
pub(crate) struct NetArgs {
    #[arg(
        help = "Coroom server URL, for example https://coroom.example.com (default: the last one you signed in to)."
    )]
    #[arg(long, value_name = "URL")]
    pub(crate) server: Option<String>,

    #[arg(help = "Always use the server's relay, without trying the direct connection.")]
    #[arg(long)]
    pub(crate) force_relay: bool,

    #[arg(
        help = "Do not ask the router to open the UDP port (UPnP, NAT-PMP or PCP) for the direct connection."
    )]
    #[arg(long)]
    pub(crate) no_port_mapping: bool,

    #[arg(
        help = "SHA-256 fingerprint of the server's self-signed certificate (the one it prints at start)."
    )]
    #[arg(long, value_name = "SHA256")]
    pub(crate) trust_fingerprint: Option<String>,

    #[arg(
        help = "Development servers only: development token instead of the account [COROOM_DEV_TOKEN]."
    )]
    #[arg(long, env = "COROOM_DEV_TOKEN", hide_env = true, value_name = "TOKEN")]
    pub(crate) dev_token: Option<String>,

    #[arg(help = "Data directory with the identity (default: the keyring or the user's).")]
    #[arg(long, value_name = "DIR")]
    pub(crate) data_dir: Option<PathBuf>,

    #[arg(help = "Development only: media without SFrame, for the A/B test (both ends alike).")]
    #[cfg(debug_assertions)]
    #[arg(long)]
    pub(crate) insecure_no_sframe: bool,
}

impl NetArgs {
    pub(crate) fn options(&self, headless: bool) -> NetOptions {
        NetOptions {
            server: self.server.clone(),
            dev_token: self.dev_token.clone().filter(|token| !token.is_empty()),
            trust_fingerprint: self.trust_fingerprint.clone(),
            force_relay: self.force_relay,
            port_mapping: !self.no_port_mapping,
            data_dir: self.data_dir.clone(),
            headless,
            local_port: None,
            #[cfg(debug_assertions)]
            insecure_no_sframe: self.insecure_no_sframe,
        }
    }
}
