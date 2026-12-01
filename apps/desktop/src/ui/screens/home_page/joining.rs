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

pub fn accept_identity(app: &mut App) -> Vec<Effect> {
    match &app.account {
        Some(account) => vec![Effect::ReadIdentity {
            url: account.server.url.clone(),
            tcp_port: account.server.tcp_port,
        }],
        None => Vec::new(),
    }
}

pub fn on_identity(app: &mut App, read: Result<String, String>) -> Vec<Effect> {
    let Some(account) = app.account.as_mut() else {
        return Vec::new();
    };
    match read {
        Ok(fingerprint) => {
            account.server.fingerprint = Some(fingerprint);
            let server = account.server.clone();
            app.settings.remember_server(server);
            let mut effects = vec![Effect::SaveSettings];
            let code = app.home.code.clone();
            app.home.code.clear();
            effects.extend(start(app, code));
            effects
        }
        Err(err) => {
            tracing::info!(error = %err, "the server's identity could not be read");
            app.home.join_failure = Some(JoinFailure::ServerSilent);
            Vec::new()
        }
    }
}
