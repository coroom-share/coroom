use super::*;

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    let state = &mut app.friends_page;
    match msg {
        Msg::ToggleAdd => {
            state.adding = !state.adding;
            state.add_error = None;
            if !state.adding {
                state.add_name.clear();
            }
            Vec::new()
        }
        Msg::AddName(name) => {
            state.add_name = name;
            state.add_error = None;
            Vec::new()
        }
        Msg::Add => {
            let name = state.add_name.trim().to_owned();
            if name.is_empty() {
                state.add_error = Some(t!("home-write-username").to_owned());
                return Vec::new();
            }
            if app
                .account
                .as_ref()
                .is_some_and(|account| account.username.eq_ignore_ascii_case(&name))
            {
                state.add_error = Some(t!("home-thats-you").to_owned());
                return Vec::new();
            }
            state.busy = true;
            vec![Effect::AddFriend(name)]
        }
        Msg::Accept(request) => {
            state.busy = true;
            vec![Effect::AcceptFriend(request)]
        }
        Msg::Decline(request) => {
            state.busy = true;
            vec![Effect::DeclineFriend(request)]
        }
        Msg::Remove { user, name } => {
            app.dialog = Some(Dialog::RemoveFriend { user, name });
            Vec::new()
        }
        Msg::Reload => {
            app.friends = Load::Loading;
            vec![Effect::LoadFriends]
        }
        Msg::ToggleOffline => {
            state.show_offline = !state.show_offline;
            state.offline_at = Some(app.now);
            Vec::new()
        }
    }
}

pub fn on_changed(app: &mut App, result: &Result<String, String>) {
    match result {
        Ok(_) => app.friends_page.adding = false,
        Err(err) if !app.friends_page.adding => app.toast(Tone::Error, err.clone()),
        Err(_) => {}
    }
}

pub(super) fn offline_shown(app: &App) -> f32 {
    let state = &app.friends_page;
    let target = if state.show_offline { 1.0 } else { 0.0 };
    let Some(at) = state.offline_at else {
        return target;
    };
    let motion = app.motion();
    let (duration, easing) = if state.show_offline {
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
    if state.show_offline {
        eased
    } else {
        1.0 - eased
    }
}

pub fn animating(app: &App) -> bool {
    let state = &app.friends_page;
    let Some(at) = state.offline_at else {
        return false;
    };
    let motion = app.motion();
    let duration = if state.show_offline {
        motion.duration(Token::Panel)
    } else {
        motion.exit_duration(Token::Panel)
    };
    app.now.saturating_duration_since(at) < duration
}
