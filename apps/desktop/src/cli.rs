use std::io::BufRead;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use coroom_desktop::account::{self, AccountOptions, FriendsAction, LoginOptions};
use coroom_desktop::probe::{ProbeOptions, Source, run_headless};
use coroom_desktop::remote::{
    AutoAllow, CONSOLE_HELP, Ended, HostAudioOptions, HostOptions, JoinAudioOptions, JoinOptions,
    NetOptions, load_identity, parse_game_capture, print_events_forwarding, run_host_console,
    run_join_console, run_join_headless, start_host, stdin_lines, wait_for_invitation,
};
use coroom_desktop::ui::{self, Launch};
use coroom_session::codec::{Backend, Codec, DecoderBackend};
use coroom_session::latency::LatencySummary;
use coroom_session::loopback::{LoopbackConfig, LoopbackPipeline};
use coroom_session::{Session, SessionError};

mod command;
use command::*;

mod account_args;
use account_args::*;

mod host_args;
use host_args::*;

mod join_args;
use join_args::*;

mod codec_args;
use codec_args::*;

mod probe_args;
use probe_args::*;

mod session;
use session::*;

mod host_join;
use host_join::*;

fn init_logging(to_file: bool) {
    coroom_desktop::logging::init(to_file);
}

fn logs_to_file(command: Option<&Command>) -> bool {
    matches!(
        command,
        None | Some(Command::Host(_) | Command::Join(_) | Command::Probe(_))
    )
}

pub fn run() -> ExitCode {
    if coroom_session::codec::ffmpeg::probe_child::run_if_requested() {
        return ExitCode::SUCCESS;
    }
    if let Some(code) = coroom_desktop::update::on_startup() {
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            init_logging(false);
            err.exit()
        }
    };
    init_logging(logs_to_file(cli.command.as_ref()));
    if let Some(units) = &cli.check {
        return check(units, cli.list);
    }
    coroom_session::codec::Capabilities::use_cache_file(
        coroom_desktop::remote::default_data_dir().join("codecs.json"),
    );
    coroom_transport::remember_addresses_in(
        coroom_desktop::remote::default_data_dir().join("addresses"),
    );
    if matches!(cli.command, Some(Command::Doctor)) {
        coroom_session::codec::Capabilities::forget_cache();
    }
    let code = match cli.command {
        Some(Command::Doctor) => doctor(),
        Some(Command::Probe(args)) => probe(&args),
        Some(Command::Host(args)) => {
            let _room = coroom_desktop::update::RoomGuard::hold();
            host(&args)
        }
        Some(Command::Join(args)) => {
            let _room = coroom_desktop::update::RoomGuard::hold();
            join(&args)
        }
        Some(Command::Login(args)) => print_result(account::login(&LoginOptions {
            account: args.account.options(),
            invitation: args.invitation.clone(),
            user: args.user.clone(),
            display_name: args.display_name.clone(),
            password_stdin: args.password_stdin,
            device_name: args.device_name.clone(),
        })),
        Some(Command::Logout(args)) => print_result(account::logout(&args.options())),
        Some(Command::Whoami(args)) => print_result(account::whoami(&args.options())),
        Some(Command::Friends { action }) => {
            let (args, action) = match action {
                FriendsCommand::List(args) => (args, FriendsAction::List),
                FriendsCommand::Add(friend) => (friend.account, FriendsAction::Add(friend.name)),
                FriendsCommand::Accept(friend) => {
                    (friend.account, FriendsAction::Accept(friend.name))
                }
                FriendsCommand::Remove(friend) => {
                    (friend.account, FriendsAction::Remove(friend.name))
                }
            };
            print_result(account::friends(&args.options(), &action))
        }
        Some(Command::Invite(args)) => print_result(account::invite(
            &args.account.options(),
            &args.name,
            &args.code,
        )),
        None => match ui::run(Launch::App) {
            Ok(_) => {
                coroom_desktop::update::finish_restart();
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
    };
    if !coroom_transport::nat::wait_for_deletions(std::time::Duration::from_secs(3)) {
        tracing::warn!("could not confirm that the port opened on the router was closed");
    }
    code
}

fn doctor() -> ExitCode {
    match coroom_desktop::doctor::report() {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
