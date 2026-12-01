use super::*;

pub(crate) fn print_result(result: Result<String, String>) -> ExitCode {
    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn windowed(launch: Launch) -> Ended {
    match ui::run(launch) {
        Ok(Some(ended)) => ended,
        Ok(None) => Ended::failed("the window closed without a summary".to_owned()),
        Err(err) => Ended::failed(err),
    }
}

pub(crate) fn report_end(ended: Ended, json: bool) -> ExitCode {
    let printed = ended
        .summary
        .as_ref()
        .map_or(ExitCode::SUCCESS, |summary| print_summary(summary, json));
    match ended.error {
        Some(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
        None => printed,
    }
}

pub(crate) fn end_code(reason: Option<SessionError>) -> ExitCode {
    match reason {
        None => ExitCode::SUCCESS,
        Some(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn check(units: &[String], list: bool) -> ExitCode {
    if list {
        println!("{}", coroom_desktop::check::units().join("\n"));
        return ExitCode::SUCCESS;
    }
    let shots = std::env::var_os("COROOM_SHOTS_DIR").map(PathBuf::from);
    print_result(coroom_desktop::check::run(units, shots.as_deref()).map(|lines| lines.join("\n")))
}
