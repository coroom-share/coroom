use super::*;

pub fn on_event(app: &mut App, event: Event) -> Vec<Effect> {
    match event {
        Event::HostStarted(Ok(preview)) => return on_started(app, preview),
        Event::HostStarted(Err(err)) => return on_start_failed(app, err),
        Event::HostGuests(guests, voice) => return on_guests(app, guests, voice),
        Event::PreviewUnavailable => {
            if let Some(room) = app.host.room.as_mut() {
                room.preview_unavailable = true;
            }
        }
        Event::HostEnded(reason) => {
            app.host.alerting = Alerting::default();
            return on_ended(app, reason);
        }
        Event::HandedOver(result) => match result {
            Ok(code) if app.host.room.is_some() => {
                app.carried_mute = app.host.room.as_ref().map(|room| room.voice.mic_muted);
                app.host.moving_to = Some(code);
                app.host.stopping = true;
                return vec![Effect::StopHost];
            }
            Ok(_) => {}
            Err(err) => {
                app.host.handoff = None;
                app.host.handing_over = false;
                app.toast(Tone::Warning, {
                    tracing::warn!(
                        error = tracing::field::display(&(err)),
                        "host-could-not-hand-over-room"
                    );
                    t!("host-could-not-hand-over-room").to_owned()
                });
            }
        },

        Event::Host(event) => return session_event(app, event),
        Event::VideoChanged(result) => {
            if app.host.room.is_some() {
                match result {
                    Ok(()) => app.toast(
                        Tone::Info,
                        t!(
                            "host-video-room-changed",
                            valor = encoding_phrase(&app.settings.video)
                        ),
                    ),
                    Err(err) => app.toast(Tone::Warning, {
                        tracing::warn!(
                            error = tracing::field::display(&(err)),
                            "host-could-not-change-video"
                        );
                        t!("host-could-not-change-video").to_owned()
                    }),
                }
            }
        }
        Event::SourceSwitched(result) => return on_source_switched(app, result),
        _ => {}
    }
    Vec::new()
}

pub(super) fn on_started(app: &mut App, preview: Arc<VideoFeed>) -> Vec<Effect> {
    let guests_muted = app.settings.room.guests_muted;
    app.host.starting = false;
    app.host.room = Some(Room {
        code: None,
        fingerprint: String::new(),
        codec: None,
        guests: Vec::new(),
        paused: false,
        preview,
        preview_unavailable: false,
        relay: None,
        muted: BTreeSet::new(),
        volumes: BTreeMap::new(),
        guests_muted,
        voice: HostVoice {
            enabled: app.settings.audio.host_voice,
            ..HostVoice::default()
        },
        mute_pending: None,
    });
    app.page = Page::Host;
    app.host.motion = RoomMotion {
        opened_at: Some(app.now),
        ..RoomMotion::default()
    };
    let shared = app.host.shared.clone();
    on_shared(app, shared.as_ref());
    let mut effects = vec![Effect::StopLobby];
    match app.host.takeover {
        Takeover::Withdrawn => {
            app.host.stopping = true;
            effects.push(Effect::StopHost);
            return effects;
        }
        Takeover::Opening => {
            let muted = app
                .guest
                .as_ref()
                .and_then(|guest| guest.stats.as_ref())
                .is_some_and(|stats| stats.mic_muted);
            if muted {
                if let Some(room) = app.host.room.as_mut() {
                    room.voice.mic_muted = true;
                    room.mute_pending = Some(true);
                }
                effects.push(Effect::SetMicMuted {
                    host: true,
                    muted: true,
                });
            }
        }
        Takeover::None | Takeover::Replied(_) => {}
    }
    effects.extend(settings::request_audio(app));
    if app.settings.audio.mic_volume != DEFAULT_VOICE_VOLUME {
        effects.push(Effect::SetMicGain {
            host: true,
            gain: voice_gain(app.settings.audio.mic_volume),
        });
    }
    effects.extend(app.preview_visibility());
    effects
}

pub(super) fn on_start_failed(app: &mut App, err: String) -> Vec<Effect> {
    app.host.starting = false;
    app.host.shared = None;
    let takeover = std::mem::take(&mut app.host.takeover);
    if takeover == Takeover::Withdrawn {
        return Vec::new();
    }
    if takeover == Takeover::Opening {
        app.toast(Tone::Warning, err.clone());
        return vec![Effect::ReplyHandoff(None)];
    }
    app.host.error = Some(err);
    vec![Effect::StartLobby]
}
