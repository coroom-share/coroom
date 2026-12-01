use super::*;

pub fn subtitle() -> &'static str {
    t!("settings-save-change-them")
}

pub fn on_open(app: &mut App) -> Vec<Effect> {
    page_effects(app, app.settings_page.page)
}

pub(super) fn page_effects(app: &mut App, page: SettingsPage) -> Vec<Effect> {
    match page {
        SettingsPage::Network if app.account.is_some() => vec![Effect::LoadUsage],
        SettingsPage::Audio => request_audio(app),
        _ => Vec::new(),
    }
}

pub(crate) fn request_audio(app: &mut App) -> Vec<Effect> {
    let state = &mut app.settings_page;
    if state.audio_refreshing {
        return Vec::new();
    }
    state.audio_refreshing = true;
    if matches!(state.audio_devices, Load::Idle | Load::Failed(_)) {
        state.audio_devices = Load::Loading;
    }
    vec![Effect::LoadAudioDevices]
}

pub(super) fn audio_visible(app: &App) -> bool {
    app.screen == Screen::Main
        && app.page == Page::Settings
        && app.settings_page.page == SettingsPage::Audio
}

pub fn next_tick(app: &App) -> Option<Instant> {
    if !audio_visible(app) {
        return None;
    }
    let state = &app.settings_page;
    if state.audio_refreshing {
        return None;
    }
    state.audio_answered_at.map(|at| at + AUDIO_REFRESH)
}

pub fn tick(app: &mut App) -> Vec<Effect> {
    if !audio_visible(app) {
        return Vec::new();
    }
    let due = app
        .settings_page
        .audio_answered_at
        .is_some_and(|at| app.now.saturating_duration_since(at) >= AUDIO_REFRESH);
    if due { request_audio(app) } else { Vec::new() }
}
