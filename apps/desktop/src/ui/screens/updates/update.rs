use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    CheckNow,
    Retry,
    Restart,
    UpdateNow,
    OpenFolder(String),
    Auto(bool),
}

pub(super) fn on(msg: Msg) -> Message {
    Message::Update(msg)
}

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::CheckNow => app.check_updates(true),
        Msg::Retry => {
            let commands = app.update.updater.retry();
            app.update_commands(commands)
        }
        Msg::Restart => {
            let commands = app.update.updater.restart().into_iter().collect();
            app.update_commands(commands)
        }
        Msg::UpdateNow => {
            let commands = app.update.updater.update_now();
            app.update_commands(commands)
        }
        Msg::OpenFolder(folder) => vec![Effect::OpenFolder(folder)],
        Msg::Auto(on) => {
            app.settings.updates.auto = on;
            let commands = app.update.updater.set_auto(on);
            let mut effects = app.settings_changed();
            effects.extend(app.update_commands(commands));
            effects
        }
    }
}

pub(super) fn version(app: &App) -> String {
    app.update
        .updater
        .release()
        .map(|release| release.version.clone())
        .unwrap_or_default()
}

pub(super) fn release_url(app: &App) -> String {
    app.update.updater.release().map_or_else(
        || crate::update::RELEASES_PAGE.to_owned(),
        |r| r.url.clone(),
    )
}

pub(super) fn trimmed(err: &str) -> &str {
    err.trim().trim_end_matches('.')
}

pub(super) fn megabytes(bytes: u64) -> u64 {
    (bytes as f64 / 1e6).round() as u64
}
