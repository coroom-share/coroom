use coroom_session::remote::JoinFailure;

use super::*;

pub fn sentence(failure: JoinFailure) -> &'static str {
    match failure {
        JoinFailure::NoRoom => t!("readiness-join-no-room"),
        JoinFailure::Full => t!("readiness-join-full"),
        JoinFailure::ServerSilent => t!("readiness-join-silent"),
        JoinFailure::IdentityChanged => t!("readiness-join-identity"),
    }
}

pub fn grouped(code: &str) -> String {
    match code.split_at_checked(3) {
        Some((head, tail)) if !tail.is_empty() => format!("{head} {tail}"),
        _ => code.to_owned(),
    }
}

pub fn start(app: &mut App, code: String) -> Vec<Effect> {
    app.home.joining = Some(code.clone());
    app.home.join_failure = None;
    guest::start(app, code)
}

pub fn on_failed(app: &mut App, failure: JoinFailure) -> Vec<Effect> {
    let effects = guest::close(app);
    if let Some(code) = app.home.joining.take() {
        app.home.code = code;
    }
    app.home.code_error = None;
    app.home.join_failure = Some(failure);
    effects
}
