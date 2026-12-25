use super::*;

pub(super) fn unix_ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

pub fn emphasize(text: &str, bold: &[&str]) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut rest = text;
    for value in bold.iter().filter(|value| !value.is_empty()) {
        if let Some(at) = rest.find(value) {
            if at > 0 {
                out.push((rest[..at].to_owned(), false));
            }
            out.push(((*value).to_owned(), true));
            rest = &rest[at + value.len()..];
        }
    }
    if !rest.is_empty() {
        out.push((rest.to_owned(), false));
    }
    out
}

pub fn active(app: &App) -> bool {
    app.guest.is_some() || app.host.is_open()
}

pub fn visible(app: &App) -> bool {
    if app.guest.is_some() {
        return app.chat.open && app.screen == Screen::Guest;
    }
    app.host.is_open() && app.screen == Screen::Main && app.page == Page::Host
}

pub(super) fn open(app: &mut App) -> Vec<Effect> {
    let mut effects = Vec::new();
    if app.away_from_room() {
        effects.extend(app.update(Message::Navigate(Page::Host)));
    }
    let now = app.now;
    if let Some(guest) = app.guest.as_mut() {
        guest::place_panel(guest, Some(Tab::Chat), now, true);
        if guest.immersive {
            effects.push(Effect::SetImmersive(false));
        }
    } else if app.host.is_open() && app.screen == Screen::Main && app.page != Page::Host {
        effects.extend(app.update(Message::Navigate(Page::Host)));
    }
    app.chat.open = true;
    app.chat.pictures.viewer = None;
    app.chat.unread = 0;
    app.chat.bubbles.clear();
    if app.chat.ready {
        app.chat.composing = true;
        effects.push(Effect::FocusChat(true));
    }
    effects
}

pub(super) fn close(app: &mut App) -> Vec<Effect> {
    let now = app.now;
    if let Some(guest) = app.guest.as_mut()
        && guest.panel == Some(Tab::Chat)
    {
        guest::place_panel(guest, None, now, true);
    }
    app.chat.open = false;
    app.chat.pictures.viewer = None;
    app.chat.confirm_clear = false;
    blur(app)
}

pub(super) fn blur(app: &mut App) -> Vec<Effect> {
    if std::mem::take(&mut app.chat.composing) {
        vec![Effect::FocusChat(false)]
    } else {
        Vec::new()
    }
}

pub fn tab_changed(app: &mut App, tab: Option<Tab>) -> Vec<Effect> {
    if tab == Some(Tab::Chat) {
        return open(app);
    }
    app.chat.open = false;
    app.chat.pictures.viewer = None;
    blur(app)
}

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::Toggle => {
            if !active(app) {
                return Vec::new();
            }
            if app.chat.open && app.chat.composing {
                if app.guest.is_some() {
                    close(app)
                } else {
                    blur(app)
                }
            } else {
                open(app)
            }
        }
        Msg::Open => {
            if active(app) {
                open(app)
            } else {
                Vec::new()
            }
        }
        Msg::Close => close(app),
        Msg::Escape => blur(app),
        Msg::Edit(action) => {
            if !matches!(action, text_editor::Action::Scroll { .. }) {
                app.chat.composing = true;
            }
            if action.is_edit() {
                app.chat.error = None;
                app.chat.pictures.send_when_ready = false;
            }
            app.chat.draft.perform(action);
            Vec::new()
        }
        Msg::Send => send(app),
        Msg::Composing(composing) => {
            app.chat.composing = composing;
            Vec::new()
        }
        Msg::WindowFocused(focused) => {
            app.chat.window_focused = focused;
            Vec::new()
        }
        Msg::AskClear => {
            app.chat.confirm_clear = app.host.is_open() && app.guest.is_none();
            Vec::new()
        }
        Msg::ConfirmClear => {
            if std::mem::take(&mut app.chat.confirm_clear) && app.host.is_open() {
                vec![Effect::ClearChat]
            } else {
                Vec::new()
            }
        }
        Msg::CancelClear => {
            app.chat.confirm_clear = false;
            Vec::new()
        }
        Msg::ShowOlder => {
            app.chat.show_all = true;
            Vec::new()
        }
        Msg::Picture(msg) => update_pictures(app, msg),
    }
}

pub(super) fn send(app: &mut App) -> Vec<Effect> {
    if app.chat.pictures.send_later() {
        return Vec::new();
    }
    let draft = app.chat.draft.text();
    let blank = draft.trim().is_empty();
    let with_pictures = !app.chat.pictures.tray.is_empty();
    if blank && !with_pictures {
        return Vec::new();
    }
    if !accepts(app) {
        app.chat.error = Some(t!("chat-still-not-available").to_owned());
        return Vec::new();
    }
    if blank {
        return send_pictures(app, String::new());
    }
    match validate_text(&draft) {
        Ok(text) if with_pictures => send_pictures(app, text),
        Ok(text) => {
            app.chat.draft = text_editor::Content::new();
            app.chat.error = None;
            app.chat.pending = Some(draft);
            vec![Effect::SendChat(text), Effect::ChatToEnd]
        }
        Err(reason) => {
            app.chat.error = Some(crate::remote::chat_text(&reason));
            Vec::new()
        }
    }
}
