use super::*;

pub(super) fn received_at(app: &App, invitation: &Invitation) -> Instant {
    app.home
        .invited_at
        .get(&invitation.from_user)
        .copied()
        .unwrap_or(app.now)
}

pub(super) fn prune_times(app: &mut App) {
    let invitations = &app.invitations;
    app.home
        .invited_at
        .retain(|user, _| invitations.iter().any(|known| known.from_user == *user));
}

pub(super) fn start_leaving(app: &mut App, invitation: Invitation, now: Instant) {
    let received = received_at(app, &invitation);
    if app.motion().exit_duration(Token::Panel).is_zero() {
        return;
    }
    app.home.leaving.push(Leaving {
        invitation,
        received,
        since: now,
    });
}

pub(super) fn exit_duration(app: &App) -> Duration {
    app.motion().exit_duration(Token::Panel)
}

pub fn tick(app: &mut App) {
    let now = app.now;
    let times = &mut app.home.invited_at;
    for invitation in &app.invitations {
        times.entry(invitation.from_user).or_insert(now);
    }
    let (expired, kept): (Vec<Invitation>, Vec<Invitation>) = std::mem::take(&mut app.invitations)
        .into_iter()
        .partition(|invitation| {
            times
                .get(&invitation.from_user)
                .is_some_and(|at| now.saturating_duration_since(*at) >= INVITATION_TTL)
        });
    app.invitations = kept;
    for invitation in expired {
        start_leaving(app, invitation, now);
    }
    let exit = exit_duration(app);
    app.home
        .leaving
        .retain(|leaving| now.saturating_duration_since(leaving.since) < exit);
    prune_times(app);
    let expired: Vec<u64> = app
        .home
        .asked_at
        .iter()
        .filter(|(_, at)| now.saturating_duration_since(**at) >= JOIN_REQUEST_TTL)
        .map(|(user, _)| *user)
        .collect();
    for user in expired {
        app.home.asked_at.remove(&user);
        let name = friend_name(app, user);
        app.toast(Tone::Neutral, t!("home-ask-not-answer", name = name));
    }
}

pub(super) fn next_step(since: Instant, now: Instant, step: Duration) -> Instant {
    let elapsed = now.saturating_duration_since(since).as_secs();
    let step_secs = step.as_secs().max(1);
    since + Duration::from_secs((elapsed / step_secs + 1) * step_secs)
}

pub fn next_tick(app: &App) -> Option<Instant> {
    let now = app.now;
    let visible = app.screen == Screen::Main && app.page == Page::Home;
    let mut next: Option<Instant> = None;
    let mut consider = |at: Instant| {
        next = Some(next.map_or(at, |next| next.min(at)));
    };
    for invitation in &app.invitations {
        let at = received_at(app, invitation);
        consider((at + INVITATION_TTL).max(now + Duration::from_millis(1)));
        if visible {
            consider(next_step(at, now, Duration::from_secs(1)));
        }
    }
    let exit = exit_duration(app);
    for leaving in &app.home.leaving {
        consider((leaving.since + exit).max(now + Duration::from_millis(1)));
    }
    for at in app.home.asked_at.values() {
        consider((*at + JOIN_REQUEST_TTL).max(now + Duration::from_millis(1)));
    }
    next
}

pub(super) fn entered(app: &App, since: Instant) -> f32 {
    let duration = app.motion().duration(Token::Panel);
    if duration.is_zero() {
        return 1.0;
    }
    let t = (app.now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32())
        .clamp(0.0, 1.0);
    if t >= 1.0 {
        1.0
    } else {
        Token::Panel.easing().value(t)
    }
}

pub(super) fn left(app: &App, since: Instant) -> f32 {
    let duration = exit_duration(app);
    if duration.is_zero() {
        return 1.0;
    }
    let t = (app.now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32())
        .clamp(0.0, 1.0);
    if t >= 1.0 { 1.0 } else { EXIT_EASING.value(t) }
}

pub fn animating(app: &App) -> bool {
    if app.screen != Screen::Main || app.page != Page::Home {
        return false;
    }
    let arriving = app
        .invitations
        .iter()
        .map(|invitation| received_at(app, invitation))
        .chain(app.home.requests_seen.values().copied())
        .any(|since| entered(app, since) < 1.0);
    arriving
        || app
            .home
            .leaving
            .iter()
            .any(|leaving| left(app, leaving.since) < 1.0)
}
