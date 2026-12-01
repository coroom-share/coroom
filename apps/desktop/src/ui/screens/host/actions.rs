use super::*;

pub(super) fn set_mode(app: &mut App, mode: ShareMode) -> Vec<Effect> {
    let host = &mut app.host;
    if host.mode == mode {
        return Vec::new();
    }
    let source = host.source();
    host.mode = mode;
    if mode.source() != source {
        host.target = None;
        host.picked = None;
        return refresh(app);
    }
    Vec::new()
}

pub fn offer_handoff(app: &mut App, guest: GuestId, name: String) -> Vec<Effect> {
    if app.host.room.is_none() || app.host.handoff.is_some() {
        return Vec::new();
    }
    app.host.handoff = Some((guest, name));
    app.host.handing_over = false;
    vec![Effect::OfferHandoff(guest)]
}

pub fn accept_handoff(app: &mut App) -> Vec<Effect> {
    if app.host.is_open() || app.guest.is_none() {
        return vec![Effect::ReplyHandoff(None)];
    }
    let host = &mut app.host;
    host.mode = ShareMode::Nothing;
    host.target = None;
    host.picked = None;
    host.takeover = Takeover::Opening;
    start(app)
}

pub(super) fn start(app: &mut App) -> Vec<Effect> {
    if app.host.is_open() {
        return Vec::new();
    }
    let audio = app.host.game_capture(&app.settings.audio.excluded_apps);
    let guests_muted = app.settings.room.guests_muted;
    let voice = app.settings.audio.host_voice;
    let now = app.now;
    let host = &mut app.host;
    host.starting = true;
    host.starting_since = Some(now);
    host.error = None;
    host.shared = Some(host.sharing());
    host.switching = None;
    host.changing_source = false;
    vec![Effect::StartHost(HostRequest {
        source: host.source(),
        share: host.share_choice(),
        input_token: host.restore_tokens.input().map(str::to_owned),
        audio,
        voice,
        guests_muted,
    })]
}

pub(super) fn change_source(app: &mut App, open: bool) -> Vec<Effect> {
    if app.host.room.is_none() {
        return Vec::new();
    }
    set_changing(app, open);
    let host = &mut app.host;
    if open || host.switching.is_some() {
        return Vec::new();
    }
    let Some(shared) = host.shared.clone() else {
        return Vec::new();
    };
    let reload = shared.mode.source() != host.source();
    host.mode = shared.mode;
    host.target = shared.target;
    host.picked = shared.picked;
    if reload {
        return refresh(app);
    }
    Vec::new()
}

pub(super) fn set_changing(app: &mut App, open: bool) {
    let (motion, now) = (app.motion(), app.now);
    app.host.changing_source = open;
    app.host.motion.source.set(open, motion, now);
}

pub(super) fn apply_source(app: &mut App) -> Vec<Effect> {
    let host = &mut app.host;
    if host.room.is_none() || host.switching.is_some() || !host.source_changed() {
        return Vec::new();
    }
    host.switching = Some(host.sharing());
    vec![Effect::SwitchSource(HostRequest {
        source: host.source(),
        share: host.share_choice(),
        input_token: host.restore_tokens.input().map(str::to_owned),
        audio: host.game_capture(&app.settings.audio.excluded_apps),
        voice: app.settings.audio.host_voice,
        guests_muted: app.settings.room.guests_muted,
    })]
}

pub fn refresh(app: &mut App) -> Vec<Effect> {
    if app.host.starting {
        return Vec::new();
    }
    let mut effects = Vec::new();
    if app.host.mode != ShareMode::Nothing {
        app.host.refreshing = true;
        effects.push(Effect::LoadShareOptions(app.host.source()));
    }
    if matches!(app.friends, Load::Idle) && app.account.is_some() {
        app.friends = Load::Loading;
        effects.push(Effect::LoadFriends);
    }
    effects
}

pub fn on_friends(app: &mut App) {
    app.host.friends_at = Some(app.now);
}

pub fn on_join_requested(app: &mut App, user: u64, name: String) {
    let visible = app.screen == Screen::Main && app.page == Page::Host;
    let room_here = app.host.room.is_some();
    if !visible || !room_here {
        app.toast(
            Tone::Info,
            t!("host-name-asks-join-in-your-room", name = name),
        );
    }
    if !room_here {
        return;
    }
    take_join_request(app, user);
    app.host.join_requests.push(JoinRequest {
        user,
        name,
        at: app.now,
    });
}

pub(super) fn take_join_request(app: &mut App, user: u64) -> Option<JoinRequest> {
    let requests = &mut app.host.join_requests;
    let at = requests.iter().position(|request| request.user == user)?;
    Some(requests.remove(at))
}

pub(super) fn dismiss_join_request(app: &mut App, user: u64) -> Option<JoinRequest> {
    let request = take_join_request(app, user)?;
    leave_request(app, request.clone(), app.now);
    Some(request)
}

pub(super) fn leave_request(app: &mut App, request: JoinRequest, since: Instant) {
    if app.motion().exit_duration(Token::Panel).is_zero() {
        return;
    }
    app.host
        .motion
        .requests_leaving
        .push(LeavingRequest { request, since });
}
