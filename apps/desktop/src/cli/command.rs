use super::*;

#[derive(Debug, Parser)]
#[command(
    name = "coroom",
    version,
    about = "Remote play with friends, end-to-end encrypted.",
    disable_help_subcommand = true,
    args_conflicts_with_subcommands = true
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Option<Command>,

    #[arg(
        long,
        num_args = 0..,
        value_name = "UNIT",
        help = "Draw the named UI units (screens) in light and dark and check every scene; name only the units you touched"
    )]
    pub(crate) check: Option<Vec<String>>,

    #[arg(long, requires = "check", help = "With --check: list the units")]
    pub(crate) list: bool,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    #[command(
        about = "Check the system: protocol, identity, capture, graphics adapter and codecs (FFmpeg)."
    )]
    Doctor,

    #[command(about = "Local latency test: capture → codec → local UDP → decode → present.")]
    Probe(ProbeArgs),

    #[command(
        about = "Open a room and share the screen (or the synthetic source) with the guests."
    )]
    Host(HostArgs),

    #[command(
        about = "Join a room with its code (or wait for a friend's invitation) and show the host's screen."
    )]
    Join(JoinArgs),

    #[command(
        about = "Sign in to a server (or create the account with an invitation code) and link this computer."
    )]
    Login(LoginArgs),

    #[command(about = "Sign out on the server and delete its credentials from this computer.")]
    Logout(AccountArgs),

    #[command(about = "Show the account and device you are signed in with and your relay use.")]
    Whoami(AccountArgs),

    #[command(about = "Friends: list (who is online), request, accept and remove.")]
    Friends {
        #[command(subcommand)]
        action: FriendsCommand,
    },

    #[command(about = "Invite an online friend to your room (the one open with `coroom host`).")]
    Invite(InviteArgs),
}
