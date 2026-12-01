use super::*;

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::ToggleDetails => {
            let state = &mut app.account_page;
            state.details = !state.details;
            state.details_at = Some(app.now);
        }
    }
    Vec::new()
}

pub fn on_open(app: &mut App) -> Vec<Effect> {
    if app.account.is_none() || app.settings_page.devices.is_loading() {
        return Vec::new();
    }
    app.settings_page.devices = match std::mem::take(&mut app.settings_page.devices) {
        Load::Loaded(devices) => Load::Loaded(devices),
        _ => Load::Loading,
    };
    vec![Effect::LoadDevices]
}

pub(super) fn details_shown(app: &App) -> f32 {
    let state = &app.account_page;
    let target = if state.details { 1.0 } else { 0.0 };
    let Some(at) = state.details_at else {
        return target;
    };
    let motion = app.motion();
    let (duration, easing) = if state.details {
        (motion.duration(Token::Panel), Token::Panel.easing())
    } else {
        (motion.exit_duration(Token::Panel), EXIT_EASING)
    };
    if duration.is_zero() {
        return target;
    }
    let t = (app.now.saturating_duration_since(at).as_secs_f32() / duration.as_secs_f32())
        .clamp(0.0, 1.0);
    let eased = if t >= 1.0 { 1.0 } else { easing.value(t) };
    if state.details { eased } else { 1.0 - eased }
}

pub fn animating(app: &App) -> bool {
    let state = &app.account_page;
    let Some(at) = state.details_at else {
        return false;
    };
    let motion = app.motion();
    let duration = if state.details {
        motion.duration(Token::Panel)
    } else {
        motion.exit_duration(Token::Panel)
    };
    app.now.saturating_duration_since(at) < duration
}

pub(super) fn on_settings(msg: settings::Msg) -> Message {
    Message::Settings(msg)
}
