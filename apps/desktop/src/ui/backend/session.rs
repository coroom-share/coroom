use super::*;

impl Backend {
    pub(crate) fn with_session(
        &self,
        account: Option<AccountOptions>,
        name: &str,
        job: impl FnOnce(account::Session) -> Event + Send + 'static,
    ) {
        let Some(options) = account else {
            return;
        };
        self.spawn(name, move |notify| {
            let event = match account::session(&options) {
                Ok(session) => job(session),
                Err(err) => {
                    Event::Failed(account::account_text(&account::AccountError::Local(err)))
                }
            };
            notify(Message::Event(event));
        });
    }

    pub(crate) fn start_lobby(&mut self, options: AccountOptions) {
        if self
            .lobby
            .as_ref()
            .is_some_and(|lobby| lobby.server == options.server)
        {
            return;
        }
        self.stop_lobby();
        let stop = Arc::new(AtomicBool::new(false));
        let (commands, inbox) = mpsc::channel();
        self.lobby = Some(Lobby {
            stop: Arc::clone(&stop),
            server: options.server.clone(),
            commands,
        });
        tracing::info!("lobby open");
        self.spawn("lobby", move |notify| {
            lobby(&options, &stop, &inbox, &notify);
        });
    }

    pub(crate) fn stop_lobby(&mut self) {
        if let Some(lobby) = self.lobby.take() {
            tracing::info!("lobby closed");
            lobby.stop.store(true, Ordering::Release);
        }
    }

    pub(crate) fn switch_source(&self, request: HostRequest, settings: &Settings) {
        let Some(session) = lock(&self.host).clone() else {
            return;
        };
        let control = match lock(&session).host_control() {
            Ok(control) => control,
            Err(err) => {
                (self.notify)(Message::Event(Event::SourceSwitched(Err(err.to_string()))));
                return;
            }
        };
        let source = host_source(request.source);
        let video = host_video(settings);
        tracing::info!(source = ?request.source, share = ?request.share.kind, "switching the source");
        self.spawn("source", move |notify| {
            let on_token = restore_token_sink(request.share.kind, Arc::clone(&notify));
            let input = request.input_token.clone();
            let switched = share_source(source, &request.share, input, video, on_token).and_then(
                |(capturer, share)| {
                    control
                        .switch_capture(capturer, share.map(coroom_session::remote::eis_provider))
                        .map_err(RoomError::Session)
                },
            );
            if switched.is_ok()
                && let coroom_session::audio::GameCapture::Apps(filter) = request.audio
                && let Err(err) = control.set_app_audio(filter)
            {
                tracing::debug!(error = %err, "audio of the new source");
            }
            match &switched {
                Ok(()) => tracing::info!("source switched"),
                Err(err) => tracing::warn!(error = %err, "could not switch the source"),
            }
            notify(Message::Event(Event::SourceSwitched(
                switched.map_err(|err| err.user_text()),
            )));
        });
    }

    pub(crate) fn set_preview_visible(&self, visible: bool) {
        if let Some(session) = lock(&self.host).clone() {
            lock(&session).set_preview_enabled(visible);
        }
    }

    pub(crate) fn set_video(&self, request: VideoRequest) {
        let Some(session) = lock(&self.host).clone() else {
            tracing::warn!("video change without an open room");
            return;
        };
        let control = lock(&session).host_control();
        self.spawn("video", move |notify| {
            let changed = match request {
                VideoRequest::Encoding {
                    codec,
                    encoder,
                    max_size,
                    fps,
                } => host_encoders(codec, encoder).and_then(|encoders| {
                    control
                        .and_then(|control| {
                            control.set_video(coroom_session::remote::VideoChange {
                                encoders: Some(encoders),
                                max_kbps: None,
                                max_size: Some(max_size),
                                fps: Some(fps),
                            })
                        })
                        .map_err(RoomError::Session)
                }),
            };
            match &changed {
                Ok(_) => tracing::info!(?request, "room video changed"),
                Err(err) => tracing::warn!(error = %err, "could not change the room video"),
            }
            notify(Message::Event(Event::VideoChanged(
                changed.map_err(|err| err.user_text()),
            )));
        });
    }

    pub(crate) fn chat_session(&self) -> Option<Shared> {
        lock(&self.host).clone().or_else(|| {
            lock(&self.guest)
                .as_ref()
                .map(|run| Arc::clone(&run.session))
        })
    }

    pub(crate) fn send_chat(&self, text: String) {
        let Some(session) = self.chat_session() else {
            (self.notify)(Message::Event(Event::ChatFailed(
                t!("chat-not-there-is-room").to_owned(),
            )));
            return;
        };
        self.spawn("chat", move |notify| {
            if let Err(err) = lock(&session).send_chat(&text) {
                tracing::warn!(error = %err, "chat message not sent");
                notify(Message::Event(Event::ChatFailed(
                    crate::remote::session_text(&err),
                )));
            }
        });
    }

    pub(crate) fn clear_chat(&self) {
        let Some(session) = lock(&self.host).clone() else {
            return;
        };
        self.spawn("chat", move |notify| {
            if let Err(err) = lock(&session).clear_chat() {
                notify(Message::Event(session_failed(&err)));
            }
        });
    }
}
