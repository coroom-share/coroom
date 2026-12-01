use super::*;

pub fn tick(app: &mut App) {
    let now = app.now;
    let (expired, kept): (Vec<JoinRequest>, Vec<JoinRequest>) =
        std::mem::take(&mut app.host.join_requests)
            .into_iter()
            .partition(|request| now.saturating_duration_since(request.at) >= JOIN_REQUEST_TTL);
    app.host.join_requests = kept;
    for request in expired {
        let since = (request.at + JOIN_REQUEST_TTL).min(now);
        leave_request(app, request, since);
    }
    let exit = app.motion().exit_duration(Token::Panel);
    let enter = app.motion().duration(Token::Panel);
    let motion = &mut app.host.motion;
    motion
        .requests_leaving
        .retain(|leaving| now.saturating_duration_since(leaving.since) < exit);
    motion
        .leaving
        .retain(|leaving| now.saturating_duration_since(leaving.since) < exit);
    motion
        .arrived
        .retain(|_, at| now.saturating_duration_since(*at) < enter);
    if motion
        .copied_at
        .is_some_and(|at| now.saturating_duration_since(at) >= COPIED)
    {
        motion.copied_at = None;
    }
    let present: Vec<GuestId> = app
        .host
        .room
        .as_ref()
        .map(|room| room.guests.iter().map(|status| status.guest).collect())
        .unwrap_or_default();
    app.host.motion.people.retain(|person, fold| match person {
        Person::Me => true,
        Person::Guest(id) => present.contains(id) || fold.animating(now),
    });
}

pub(super) fn room_visible(app: &App) -> bool {
    app.screen == Screen::Main && app.page == Page::Host && app.host.room.is_some()
}

pub fn next_tick(app: &App) -> Option<Instant> {
    let now = app.now;
    let soon = now + Duration::from_millis(1);
    let visible = app.screen == Screen::Main && app.page == Page::Host;
    let mut next: Option<Instant> = None;
    let mut consider = |at: Instant| {
        next = Some(next.map_or(at, |next| next.min(at)));
    };
    let second = |since: Instant| {
        let elapsed = now.saturating_duration_since(since).as_secs();
        since + Duration::from_secs(elapsed + 1)
    };
    if let Some(oldest) = app
        .host
        .join_requests
        .iter()
        .map(|request| request.at)
        .min()
    {
        consider((oldest + JOIN_REQUEST_TTL).max(soon));
        if visible {
            consider(second(oldest));
        }
    }
    let exit = app.motion().exit_duration(Token::Panel);
    let motion = &app.host.motion;
    for leaving in &motion.requests_leaving {
        consider((leaving.since + exit).max(soon));
    }
    for leaving in &motion.leaving {
        consider((leaving.since + exit).max(soon));
    }
    if let Some(at) = motion.copied_at {
        consider((at + COPIED).max(soon));
    }
    if room_visible(app)
        && !held(app)
        && let Some(since) = motion.live_since
    {
        consider(second(since));
    }
    if let Some(at) = alert_deadline(app) {
        consider(at);
    }
    next
}

pub(super) fn progress(app: &App, since: Instant, token: Token, delay: Duration) -> f32 {
    let duration = app.motion().duration(token);
    let start = since + delay;
    if duration.is_zero() || app.now < since {
        return if app.now >= start { 1.0 } else { 0.0 };
    }
    let t = (app.now.saturating_duration_since(start).as_secs_f32() / duration.as_secs_f32())
        .clamp(0.0, 1.0);
    if t >= 1.0 {
        1.0
    } else {
        token.easing().value(t)
    }
}

pub(super) fn exit_progress(app: &App, since: Instant) -> f32 {
    let duration = app.motion().exit_duration(Token::Panel);
    if duration.is_zero() {
        return 1.0;
    }
    let t = (app.now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32())
        .clamp(0.0, 1.0);
    if t >= 1.0 { 1.0 } else { EXIT_EASING.value(t) }
}

pub fn animating(app: &App) -> bool {
    let visible = app.screen == Screen::Main && app.page == Page::Host;
    if !visible || (app.host.room.is_none() && app.host.motion.preset.is_none()) {
        return false;
    }
    let now = app.now;
    let motion = &app.host.motion;
    let moment = app.motion().duration(Token::Moment);
    let panel = app.motion().duration(Token::Panel);
    let exit = app.motion().exit_duration(Token::Panel);
    let within = |at: Option<Instant>, duration: Duration| {
        at.is_some_and(|at| now.saturating_duration_since(at) < duration)
    };
    within(motion.opened_at, moment)
        || within(motion.code_at, moment)
        || within(motion.glow_at, moment)
        || within(motion.live_ended, app.motion().duration(Token::Screen))
        || within(motion.copied_at, panel)
        || within(motion.preset.map(|(_, at)| at), panel)
        || motion.source.animating(now)
        || motion.people.values().any(|fold| fold.animating(now))
        || motion.arrived.values().any(|at| within(Some(*at), panel))
        || motion.leaving.iter().any(|l| within(Some(l.since), exit))
        || motion
            .requests_leaving
            .iter()
            .any(|l| within(Some(l.since), exit))
        || app.host.join_requests.iter().any(|request| {
            within(Some(request.at), panel)
                && !motion.settled.is_some_and(|settled| request.at <= settled)
        })
}

pub fn settle(app: &mut App) {
    let now = app.now;
    let motion = &mut app.host.motion;
    motion.settled = Some(now);
    motion.opened_at = None;
    motion.code_at = None;
    motion.copied_at = None;
    motion.glow_at = None;
    motion.live_ended = None;
    motion.preset = None;
    motion.arrived.clear();
    motion.leaving.clear();
    motion.requests_leaving.clear();
    motion.source = motion.source.at_rest();
    for fold in motion.people.values_mut() {
        *fold = fold.at_rest();
    }
}
