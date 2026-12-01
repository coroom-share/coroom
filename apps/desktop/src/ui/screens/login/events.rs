use super::*;

pub fn on_event(app: &mut App, event: Event) -> Vec<Effect> {
    if matches!(event, Event::SignedIn(_) | Event::NoSavedSession) && app.login.abandoned > 0 {
        app.login.abandoned -= 1;
        return Vec::new();
    }
    match event {
        Event::Probed { url, result } => {
            if matches!(&app.login.probe, Probe::Checking { url: checking, .. } if *checking == url)
            {
                app.login.probe = match result {
                    Ok(probe) => Probe::Done { url, probe },
                    Err(err) => Probe::Failed(err),
                };
                if let Probe::Done { probe, .. } = &app.login.probe
                    && matches!(
                        crate::update::protocol_gap(probe.protocol),
                        Some(crate::update::ProtocolGap::ClientOlder { .. })
                    )
                {
                    return app.extra_update_check();
                }
            }
            Vec::new()
        }
        Event::NoSavedSession => {
            let state = &mut app.login;
            state.restoring = false;
            if state.server.is_some() && state.step == Step::Servers {
                state.step = Step::SignIn;
            }
            Vec::new()
        }
        Event::SignedIn(Ok(account)) => {
            let state = &mut app.login;
            state.busy = false;
            state.restoring = false;
            state.password.clear();
            state.password2.clear();
            state.code.clear();
            state.invitation = false;
            state.error = None;
            let mut server = account.server.clone();
            server.username = Some(account.username.clone());
            app.settings.remember_server(server);
            app.account = Some(account);
            app.screen = Screen::Main;
            app.page = Page::Home;
            app.friends = crate::ui::app::Load::Loading;
            vec![
                Effect::SaveSettings,
                Effect::LoadFriends,
                Effect::LoadUsage,
                Effect::StartLobby,
            ]
        }
        Event::SignedIn(Err(err)) => {
            let state = &mut app.login;
            state.busy = false;
            if state.restoring && state.server.is_some() {
                state.restoring = false;
                state.step = Step::SignIn;
                state.error = Some(t!("login-could-not-recover-session", err = err));
            } else if state.restoring {
                state.restoring = false;
                state.step = if app.settings.servers.is_empty() {
                    Step::AddServer
                } else {
                    Step::Servers
                };
                state.error = Some(t!("login-could-not-recover-session", err = err));
            } else {
                state.error = Some(t!("login-could-not-sign-in", err = err));
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}
