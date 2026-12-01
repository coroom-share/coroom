use std::io::{BufRead, IsTerminal};
use std::process::ExitCode;

use clap::Parser;
use coroom_server::config::{AdminCommand, ServerCommand};
use coroom_server::{Config, Server};
use tracing::{error, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(std::io::stdout().is_terminal())
        .init();

    let config = match Config::try_parse() {
        Ok(config) => config,
        Err(err) => return report_parse_error(&err),
    };
    match config.command.clone() {
        None | Some(ServerCommand::Serve) => serve(config).await,
        Some(ServerCommand::Migrate) => report(
            coroom_server::migrate(&config).await,
            &format!("Database up to date: {}", config.database_path().display()),
        ),
        Some(ServerCommand::Backup { path }) => report(
            coroom_server::backup(&config, &path).await,
            &format!(
                "Backup written to {} (restore it by stopping the server and putting it in the \
                 data directory as {}).",
                path.display(),
                coroom_server::db::DATABASE_FILE
            ),
        ),
        Some(ServerCommand::Admin {
            command:
                AdminCommand::ResetPassword {
                    username,
                    password_stdin,
                },
        }) => {
            let password = match read_password(password_stdin) {
                Ok(password) => password,
                Err(err) => {
                    eprintln!("error: {err}");
                    return ExitCode::FAILURE;
                }
            };
            report(
                coroom_server::reset_password(&config, &username, &password).await,
                &format!("Password for \"{username}\" changed; their sessions have been closed."),
            )
        }
    }
}

fn report(result: Result<(), coroom_server::ServerError>, done: &str) -> ExitCode {
    match result {
        Ok(()) => {
            println!("{done}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn read_password(from_stdin: bool) -> Result<String, String> {
    let failed = |err: std::io::Error| format!("could not read the password: {err}");
    if from_stdin {
        let mut line = String::new();
        std::io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(failed)?;
        return Ok(line.trim_end_matches(['\r', '\n']).to_owned());
    }
    let first = rpassword::prompt_password("New password: ").map_err(|err| {
        format!("could not read the password (no terminal? use --password-stdin): {err}")
    })?;
    let second = rpassword::prompt_password("Repeat it: ").map_err(failed)?;
    if first != second {
        return Err("the passwords do not match".to_owned());
    }
    Ok(first)
}

async fn serve(config: Config) -> ExitCode {
    let server = match Server::bind(&config).await {
        Ok(server) => server,
        Err(err) => {
            error!("could not start: {err}");
            return ExitCode::FAILURE;
        }
    };
    match server.run(shutdown_signal()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn report_parse_error(err: &clap::Error) -> ExitCode {
    use clap::error::{ContextKind, ErrorKind};

    let context = |kind| {
        err.get(kind)
            .map(|value| value.to_string())
            .unwrap_or_default()
    };
    let message = match err.kind() {
        ErrorKind::DisplayHelp
        | ErrorKind::DisplayVersion
        | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            return match err.print() {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            };
        }
        ErrorKind::UnknownArgument => {
            format!("unknown argument: {}", context(ContextKind::InvalidArg))
        }
        ErrorKind::InvalidSubcommand => format!(
            "unknown command: {}",
            context(ContextKind::InvalidSubcommand)
        ),
        ErrorKind::MissingRequiredArgument => format!(
            "missing required argument: {}",
            context(ContextKind::InvalidArg)
        ),
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => format!(
            "invalid value for {} (or its COROOM_* variable): {}",
            context(ContextKind::InvalidArg),
            context(ContextKind::InvalidValue)
        ),
        _ => "invalid configuration".to_owned(),
    };
    eprintln!("error: {message}\n\nTry `coroom-server --help` to see the options.");
    ExitCode::from(2)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            warn!("could not listen for Ctrl+C: {err}");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(err) => {
                warn!("could not listen for SIGTERM: {err}");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}
