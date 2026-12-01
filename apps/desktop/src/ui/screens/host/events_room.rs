use super::*;

pub(super) fn on_guests(
    app: &mut App,
    guests: Vec<GuestStatus>,
    mut voice: HostVoice,
) -> Vec<Effect> {
    let mut effects = Vec::new();
    if let Some(room) = app.host.room.as_mut() {
        if let Some(muted) = room.mute_pending {
            if voice.mic_muted == muted {
                room.mute_pending = None;
            } else {
                voice.mic_muted = muted;
            }
        }
        room.voice = voice;
        room.volumes
            .retain(|id, _| guests.iter().any(|status| status.guest == *id));
        room.muted
            .retain(|id| guests.iter().any(|status| status.guest == *id));
        for status in &guests {
            let muted = app.settings.audio.voice_muted(&status.name);
            if muted != room.muted.contains(&status.guest) {
                if muted {
                    room.muted.insert(status.guest);
                } else {
                    room.muted.remove(&status.guest);
                }
                effects.push(Effect::SetVoiceMuted {
                    host: true,
                    source: status.guest.0,
                    muted,
                });
            }
        }
        for status in &guests {
            if room.volumes.contains_key(&status.guest) {
                continue;
            }
            let percent = app.settings.audio.voice_volume(&status.name);
            if percent != DEFAULT_VOICE_VOLUME {
                room.volumes.insert(status.guest, percent);
                effects.push(Effect::SetVoiceGain {
                    host: true,
                    source: status.guest.0,
                    gain: voice_gain(percent),
                });
            }
        }
        let now = app.now;
        let motion = &mut app.host.motion;
        for status in &guests {
            if !room.guests.iter().any(|old| old.guest == status.guest) {
                motion.arrived.entry(status.guest).or_insert(now);
            }
        }
        for (index, old) in room.guests.iter().enumerate() {
            let gone = !guests.iter().any(|status| status.guest == old.guest);
            let known = motion.leaving.iter().any(|l| l.status.guest == old.guest);
            if gone && !known {
                motion.leaving.push(LeavingGuest {
                    status: old.clone(),
                    index,
                    since: now,
                });
            }
        }
        room.guests = guests;
    }
    effects
}

pub(super) fn on_ended(app: &mut App, reason: Option<String>) -> Vec<Effect> {
    let was_open = app.host.room.take().is_some();
    if std::mem::take(&mut app.host.takeover) == Takeover::Withdrawn {
        let host = &mut app.host;
        host.join_requests.clear();
        host.shared = None;
        host.switching = None;
        host.starting = false;
        host.stopping = false;
        host.changing_source = false;
        host.motion = RoomMotion::default();
        if app.page == Page::Host {
            app.page = Page::Home;
        }
        return if app.guest.is_none() && app.account.is_some() {
            vec![Effect::StartLobby]
        } else {
            Vec::new()
        };
    }
    let host = &mut app.host;
    host.join_requests.clear();
    host.shared = None;
    host.switching = None;
    host.starting = false;
    host.stopping = false;
    host.changing_source = false;
    host.motion = RoomMotion::default();
    if let Some(reason) = reason {
        app.toast(Tone::Error, reason);
    } else if was_open {
        app.toast(Tone::Info, t!("host-you-have-let-share"));
    }
    app.host.handoff = None;
    app.host.handing_over = false;
    if let Some(code) = app.host.moving_to.take() {
        return crate::ui::screens::guest::start(app, code);
    }
    if app.page == Page::Host && !was_open {
        app.page = Page::Home;
    }
    if app.account.is_some() {
        vec![Effect::StartLobby]
    } else {
        Vec::new()
    }
}

pub(super) fn on_source_switched(app: &mut App, result: Result<(), String>) -> Vec<Effect> {
    let requested = app.host.switching.take();
    if app.host.room.is_none() {
        return Vec::new();
    }
    match result {
        Ok(()) => {
            let stopped = requested
                .as_ref()
                .is_some_and(|sharing| sharing.mode == ShareMode::Nothing);
            app.toast(
                Tone::Info,
                if stopped {
                    t!("host-already-not-you-share-nothing")
                } else {
                    t!("host-now-you-share-another-thing")
                },
            );
            if requested.is_some() {
                on_shared(app, requested.as_ref());
                app.host.shared = requested;
            }
            set_changing(app, false);
        }
        Err(err) => app.toast(Tone::Warning, {
            tracing::warn!(
                error = tracing::field::display(&(err)),
                "host-could-not-change-font"
            );
            t!("host-could-not-change-font").to_owned()
        }),
    }
    Vec::new()
}
