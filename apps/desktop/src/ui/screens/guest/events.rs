use super::*;

pub fn corrupt_video_notice(
    window: &mut Option<(Instant, u64)>,
    last_notice: &mut Option<Instant>,
    errors: u64,
    now: Instant,
) -> bool {
    let (since, at_start) = *window.get_or_insert((now, errors));
    if now.duration_since(since) < DECODE_WINDOW {
        return false;
    }
    *window = Some((now, errors));
    if errors.saturating_sub(at_start) < DECODE_ERRORS_NOTICE {
        return false;
    }
    if last_notice.is_some_and(|at| now.duration_since(at) < CORRUPT_NOTICE_PERIOD) {
        return false;
    }
    *last_notice = Some(now);
    true
}

pub fn on_event(app: &mut App, event: Event) -> Vec<Effect> {
    let now = app.now;
    match event {
        Event::GuestStarted(Ok(feed)) => {
            if let Some(state) = app.guest.as_mut() {
                state.feed = feed;
                state.game_volume = app.settings.audio.game_volume;
                let mut effects = Vec::new();
                if state.game_volume != DEFAULT_VOICE_VOLUME {
                    effects.push(Effect::SetGameGain {
                        gain: voice_gain(state.game_volume),
                    });
                }
                if app.settings.audio.mic_volume != DEFAULT_VOICE_VOLUME {
                    effects.push(Effect::SetMicGain {
                        host: false,
                        gain: voice_gain(app.settings.audio.mic_volume),
                    });
                }
                if app.carried_mute.take() == Some(true) {
                    effects.push(Effect::SetMicMuted {
                        host: false,
                        muted: true,
                    });
                }
                return effects;
            }
        }
        Event::GuestStarted(Err(err)) => {
            app.carried_mute = None;
            app.dialog = Some(Dialog::SessionEnded {
                title: t!("room-could-not-join-in").to_owned(),
                text: err,
            });
        }
        Event::GuestStats(stats) => {
            let mut notice = None;
            let mut corrupt = false;
            let mut before_slot = None;
            if let Some(state) = app.guest.as_mut() {
                let before = state.stats.as_ref().map(|old| old.allowed);
                before_slot = before.and_then(|allowed| allowed.gamepad_slot);
                if let Some(before) = before {
                    notice = permissions_notice(before, stats.allowed);
                }
                corrupt = corrupt_video_notice(
                    &mut state.decode_window,
                    &mut state.corrupt_notice_at,
                    stats.summary.decode_errors,
                    now,
                );
                let level_before = state.level();
                state.stats = Some(*stats);
                let order = talk_order(&state.talk_order, &talking_now(state));
                state.talk_since.retain(|guest, _| order.contains(guest));
                for guest in &order {
                    state.talk_since.entry(*guest).or_insert(now);
                }
                state.talk_order = order;
                if state.level() != level_before && level_before.is_some() {
                    state.level_changed_at = Some(now);
                }
                state.tick(now);
            }
            let gained_pad = before_slot.is_none()
                && app
                    .guest
                    .as_ref()
                    .and_then(|state| state.stats.as_ref())
                    .is_some_and(|stats| stats.allowed.gamepad_slot.is_some());
            if gained_pad && let Some(state) = app.guest.as_mut() {
                state.pad_picker_dismissed = false;
            }
            let pad = app
                .guest
                .as_ref()
                .and_then(|state| pad_status(app, state, now));
            let sending = app
                .guest
                .as_ref()
                .and_then(|state| state.pads.as_ref())
                .and_then(|pads| pads.iter().find(|pad| pad.active))
                .map(|pad| pad.key.name.clone());
            let slot = app
                .guest
                .as_ref()
                .and_then(|state| state.stats.as_ref())
                .and_then(|stats| stats.allowed.gamepad_slot);
            match (notice, pad) {
                (_, Some(pad)) if gained_pad && pad.problem.is_some() => {
                    app.toast(pad.tone, pad.text);
                }
                (Some((tone, _)), Some(_)) if gained_pad && sending.is_some() => app.toast(
                    tone,
                    t!(
                        "room-controller-given-you-send",
                        slot = slot.unwrap_or_default(),
                        name = sending.unwrap_or_default()
                    ),
                ),
                (Some((tone, text)), _) => app.toast(tone, text),
                (None, _) => {}
            }
            if corrupt {
                app.toast(Tone::Warning, t!("room-video-arrives-damaged").to_owned());
            }
        }
        Event::GuestEnded(reason) => {
            let Some(state) = app.guest.as_ref() else {
                return Vec::new();
            };
            match std::mem::take(&mut app.host.takeover) {
                Takeover::Replied(_) => return close(app),
                Takeover::Withdrawn => app.host.takeover = Takeover::Withdrawn,
                Takeover::Opening | Takeover::None => {}
            }
            if let Some(code) = state.moving_to.clone() {
                if let Some(old) = app.guest.take() {
                    old.feed.close();
                }
                return start(app, code);
            }
            if app.probe {
                return close(app);
            }
            match reason {
                None if state.leaving => return close(app),
                None => {
                    app.dialog = Some(Dialog::SessionEnded {
                        title: t!("room-session-has-finished").to_owned(),
                        text: t!("room-host-has-closed-room").to_owned(),
                    });
                }
                Some(end)
                    if state.unreachable
                        || (end.kind == EndKind::Network && state.phase == Phase::Video) =>
                {
                    if let Some(state) = app.guest.as_mut() {
                        state.reconnecting = None;
                        state.unreachable = true;
                    }
                    return vec![Effect::SetImmersive(false)];
                }
                Some(end) => {
                    let title = match end.kind {
                        EndKind::Removed => t!("room-host-you-has-kicked"),
                        EndKind::RoomClosed => t!("room-host-has-closed-room-2"),
                        EndKind::Network => t!("room-lost-connection-with"),
                        EndKind::Other => t!("room-session-has-finished"),
                    };
                    app.dialog = Some(Dialog::SessionEnded {
                        title: title.to_owned(),
                        text: end.text,
                    });
                }
            }
            return vec![Effect::SetImmersive(false)];
        }
        Event::Guest(SessionEvent::Trouble { trouble, active }) => {
            return on_trouble(app, trouble, active);
        }
        Event::Guest(event) => return session_event(app, event),
        _ => {}
    }
    Vec::new()
}
