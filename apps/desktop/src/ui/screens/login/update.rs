use super::*;

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    let state = &mut app.login;
    match msg {
        Msg::AddServer => {
            state.step = Step::AddServer;
            state.probe = Probe::Idle;
            state.trusted = false;
            state.error = None;
        }
        Msg::Choose(url) => {
            if let Some(entry) = app.settings.servers.iter().find(|s| s.url == url) {
                if app
                    .account
                    .as_ref()
                    .is_some_and(|account| account.server.url == url)
                {
                    return stay_here(app);
                }
                state.username = entry.username.clone().unwrap_or_default();
                state.server = Some(entry.clone());
                state.error = None;
                state.errors = FieldErrors::default();
                state.restoring = true;
                state.waiting_since = app.now;
                return vec![Effect::Resume(entry.clone())];
            }
        }
        Msg::StayHere => return stay_here(app),
        Msg::Forget(url) => {
            app.dialog = Some(crate::ui::app::Dialog::ForgetServer {
                host: host_of(&url),
                url,
            });
        }
        Msg::Url(url) => {
            state.url = url;
            state.url_error = None;
            state.probe = Probe::Idle;
            state.trusted = false;
        }
        Msg::Check => match normalize_url(&state.url) {
            Ok(url) => {
                state.url = url.clone();
                state.probe = Probe::Checking {
                    url: url.clone(),
                    since: app.now,
                };
                return vec![Effect::Probe {
                    url,
                    tcp_port: None,
                }];
            }
            Err(err) => state.url_error = Some(err),
        },
        Msg::Trust => state.trusted = true,
        Msg::Continue => {
            if let Probe::Done { url, probe } = &state.probe
                && (probe.untrusted.is_none() || state.trusted)
            {
                state.server = Some(ServerEntry {
                    url: url.clone(),
                    fingerprint: probe.untrusted.as_ref().map(|_| probe.fingerprint.clone()),
                    tcp_port: None,
                    username: None,
                });
                state.step = Step::SignIn;
                state.error = None;
            }
        }
        Msg::Back => {
            state.error = None;
            state.errors = FieldErrors::default();
            state.step = match state.step {
                Step::SignIn | Step::AddServer if !app.settings.servers.is_empty() => Step::Servers,
                _ => Step::AddServer,
            };
        }
        Msg::Username(value) => state.username = value,
        Msg::Password(value) => state.password = value,
        Msg::Password2(value) => state.password2 = value,
        Msg::DisplayName(value) => state.display_name = value,
        Msg::Device(value) => state.device = value,
        Msg::Code(value) => state.code = value.trim().to_owned(),
        Msg::ToggleInvitation => {
            state.invitation = !state.invitation;
            state.errors = FieldErrors::default();
            state.error = None;
        }
        Msg::Submit => {
            if state.busy {
                return Vec::new();
            }
            state.errors = validate(state);
            let Some(server) = state.server.clone() else {
                state.step = Step::Servers;
                return Vec::new();
            };
            if !state.errors.is_empty() {
                return Vec::new();
            }
            state.busy = true;
            state.waiting_since = app.now;
            state.error = None;
            let display = state.display_name.trim();
            return vec![Effect::SignIn {
                server,
                username: state.username.trim().to_owned(),
                password: state.password.clone(),
                device: state.device.trim().to_owned(),
                invitation: state.invitation.then(|| {
                    (
                        state.code.clone(),
                        (!display.is_empty()).then(|| display.to_owned()),
                    )
                }),
            }];
        }
        Msg::CancelWait => {
            if state.busy || state.restoring {
                state.abandoned += 1;
                state.busy = false;
                state.restoring = false;
                state.error = None;
                if state.step == Step::Servers && app.settings.servers.is_empty() {
                    state.step = Step::AddServer;
                }
            }
        }
    }
    Vec::new()
}

pub(super) fn stay_here(app: &mut App) -> Vec<Effect> {
    app.login.restoring = false;
    app.login.error = None;
    app.screen = Screen::Main;
    vec![Effect::StartLobby]
}
