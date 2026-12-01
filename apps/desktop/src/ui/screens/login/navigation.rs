use super::*;

pub fn can_go_back(app: &App) -> bool {
    match app.login.step {
        Step::Servers => app.account.is_some() && !app.login.restoring,
        Step::AddServer => !app.settings.servers.is_empty(),
        Step::SignIn => !app.login.busy,
    }
}

pub fn back(app: &mut App) -> Vec<Effect> {
    if !can_go_back(app) {
        return Vec::new();
    }
    match app.login.step {
        Step::Servers => stay_here(app),
        _ => update(app, Msg::Back),
    }
}

pub fn forget(app: &mut App, url: String) -> Vec<Effect> {
    app.settings.forget_server(&url);
    if app.settings.servers.is_empty() {
        app.login.step = Step::AddServer;
    }
    vec![Effect::SaveSettings, Effect::ForgetCredentials(url)]
}
