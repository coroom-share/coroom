use super::*;

impl Backend {
    pub(crate) fn start_host(
        &mut self,
        options: AccountOptions,
        request: HostRequest,
        settings: &Settings,
    ) {
        let video = &settings.video;
        let (width, height) = video.max_resolution.size();
        let idle_audio = (request.audio == coroom_session::audio::GameCapture::None).then(|| {
            settings
                .audio
                .excluded_apps
                .iter()
                .map(|app| coroom_session::audio::apps::normalize(&app.key))
                .collect::<Vec<_>>()
        });
        let mut host = HostOptions {
            net: net_options(&options, settings),
            source: host_source(request.source),
            share: request.share,
            input_token: request.input_token,
            video: host_video(settings),
            codec: codec_preference(video.codec),
            encoder: video.encoder.backend(),
            auto_allow: AutoAllow::default(),
            guests_muted: request.guests_muted,
            gamepad_to_keys: false,
            audio: HostAudioOptions {
                game: request.audio,
                voice: request.voice,
                mic: settings.audio.microphone.clone(),
                speaker: settings.audio.speaker.clone(),
                frame_ms: 10,
                noise_suppression: settings.audio.noise_suppression,
                noise_quality: settings.audio.noise_quality.processing(),
            },
            invites: Vec::new(),
        };
        tracing::info!(
            source = ?request.source,
            share = ?host.share.kind,
            codec = ?host.codec,
            encoder = ?host.encoder,
            width,
            height,
            fps = video.fps,
            yuv444 = video.chroma_444,
            hdr = video.hdr,
            "opening the room"
        );
        let slot = Arc::clone(&self.host);
        let preview = VideoFeed::new(None, Arc::clone(&self.wake), None);
        let on_panic: fn(String) -> Event = |reason| Event::HostEnded(Some(reason));
        self.spawn_or("room", on_panic, move |notify| {
            if let Some(excluded) = idle_audio {
                host.audio.game = crate::remote::idle_room_game_capture(excluded);
            }
            let on_token = restore_token_sink(host.share.kind, Arc::clone(&notify));
            let prepared =
                load_identity(crate::ui::settings::explicit_data_dir().as_deref(), false)
                    .map_err(RoomError::Identity)
                    .and_then(|(identity, _)| prepare_host(identity, &host, on_token));
            let mut session = match prepared {
                Ok(session) => Live::new(session),
                Err(err) => {
                    tracing::warn!(error = %err, "could not prepare the room");
                    notify(Message::Event(Event::HostStarted(Err(err.user_text()))));
                    return;
                }
            };
            let feed = Arc::clone(&preview);
            let preview_notify = Arc::clone(&notify);
            session.set_preview(Some(PreviewTap::new(Box::new(move |frame| match frame {
                Some(frame) => {
                    if let Ok(frame) = to_present_frame(frame) {
                        feed.push(frame, None, None);
                    }
                }
                None => preview_notify(Message::Event(Event::PreviewUnavailable)),
            }))));
            let gate = StartGate::new();
            gate.watch(HOST_START_TIMEOUT, Arc::clone(&notify), || {
                Event::HostStarted(Err(t!(
                    "backend-room-not-answered",
                    secs = HOST_START_TIMEOUT.as_secs()
                )))
            });
            let started = start_prepared_host(&mut session);
            if !gate.settle() {
                tracing::warn!("the room started after the deadline; closing it");
                session.close();
                return;
            }
            if let Err(err) = started {
                tracing::warn!(error = %err, "could not open the room");
                notify(Message::Event(Event::HostStarted(Err(err.user_text()))));
                return;
            }
            tracing::info!("room open");
            let events = session.events();
            let session = Arc::new(Mutex::new(session));
            let old = lock(&slot).replace(Arc::clone(&session));
            if let Some(old) = old {
                close_detached(old);
            }
            notify(Message::Event(Event::HostStarted(Ok(preview))));
            poll_host_guests(Arc::downgrade(&session), Arc::clone(&notify));
            let ended = forward_events(events, &notify, Event::Host, &session, "host");
            drop(take_if(&slot, |current| Arc::ptr_eq(current, &session)));
            close_detached(session);
            tracing::info!(
                reason = ended
                    .as_ref()
                    .map_or_else(|| "normal close".to_owned(), SessionError::to_string),
                "room closed"
            );
            notify(Message::Event(Event::HostEnded(
                ended.as_ref().map(crate::remote::session_text),
            )));
        });
    }
}
