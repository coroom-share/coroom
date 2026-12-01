use super::*;

pub fn start(app: &mut App, code: String) -> Vec<Effect> {
    app.guest = Some(State::new(code.clone(), VideoFeed::detached(), app.now));
    app.screen = Screen::Guest;
    app.page = Page::Host;
    app.account_menu = false;
    vec![Effect::StopLobby, Effect::Join(code)]
}

pub fn pad_paused(app: &App) -> bool {
    app.away_from_room() || app.guest.as_ref().is_some_and(|guest| guest.video_off)
}

pub fn rail_shown(app: &App) -> bool {
    app.screen == Screen::Guest && !app.fullscreen && !app.probe && app.account.is_some()
}

pub fn video_left(app: &App) -> f32 {
    if !rail_shown(app) {
        return 0.0;
    }
    let rail = if ui::rail_is_wide(app.window.width) {
        ui::RAIL_WIDE
    } else {
        ui::RAIL_NARROW
    };
    rail + 1.0
}

pub fn pointer_over_ui(app: &App, position: iced_core::Point, size: iced_core::Size) -> bool {
    let Some(state) = app.guest.as_ref() else {
        return true;
    };
    if state.phase != Phase::Video
        || !app.toasts.is_empty()
        || state.alert().is_some_and(|alert| alert.action().is_some())
        || state.video_off_shown()
    {
        return true;
    }
    if position.x <= video_left(app) {
        return true;
    }
    let now = app.now;
    let mut top = space::S + size::VIDEO_BAR + space::S;
    if state.sound_menu {
        top += SOUND_MENU_HEIGHT;
    }
    if (state.bar_visible(now) || state.pill_visible(now, app.fullscreen)) && position.y <= top {
        return true;
    }
    if state.panel.is_some() && position.x >= size.width - (size::STATS_PANEL + 2.0 * space::S) {
        return true;
    }
    let bottom = if app.chat.bubbles.is_empty() {
        NOTICE_HEIGHT + 2.0 * space::S
    } else {
        4.0 * (size::CONTROL + space::S) + 2.0 * space::S
    };
    let notice = state.notice(now).is_some() || state.pill_visible(now, app.fullscreen);
    (notice || !app.chat.bubbles.is_empty()) && position.y >= size.height - bottom
}

pub fn leave(app: &mut App) -> Vec<Effect> {
    match app.guest.as_mut() {
        Some(state) if state.unreachable => close(app),
        Some(state) if !state.leaving => {
            state.leaving = true;
            vec![Effect::SetImmersive(false), Effect::Leave]
        }
        _ => Vec::new(),
    }
}

pub fn close(app: &mut App) -> Vec<Effect> {
    if let Some(state) = app.guest.take() {
        state.feed.close();
    }
    app.dialog = None;
    app.chat.open = false;
    app.chat.composing = false;
    let mut effects = vec![Effect::SetImmersive(false)];
    if app.fullscreen {
        effects.push(Effect::SetFullscreen(false));
    }
    if app.probe {
        effects.push(Effect::Quit);
        return effects;
    }
    if app.host.room.is_some() {
        app.screen = Screen::Main;
        app.page = Page::Host;
    } else if app.account.is_some() {
        app.screen = Screen::Main;
        app.page = Page::Home;
        effects.push(Effect::StartLobby);
    } else {
        app.screen = Screen::Login;
    }
    effects
}
