use super::*;

impl Backend {
    pub fn start_join(&mut self, identity: Option<Identity>, options: JoinOptions) {
        let feed = self.feed(self.importer.clone());
        let output = self.output.clone();
        let slot = Arc::clone(&self.guest);
        let result = Arc::clone(&self.guest_result);
        let cancel = Arc::new(AtomicBool::new(false));
        self.join_cancel = Some(Arc::clone(&cancel));
        tracing::info!(
            decoder = ?options.decoder,
            yuv444 = options.yuv444,
            hdr = options.hdr,
            "joining a room"
        );
        let on_panic: fn(String) -> Event =
            |reason| Event::GuestEnded(Some(GuestEnd::other(reason)));
        self.spawn_or("guest", on_panic, move |notify| {
            let identity = match identity {
                Some(identity) => Ok(identity),
                None => load_identity(crate::ui::settings::explicit_data_dir().as_deref(), false)
                    .map(|(identity, _)| identity),
            };
            let sink = Box::new(FeedSink::new(Arc::clone(&feed)));
            let started = identity
                .map_err(crate::remote::JoinError::from)
                .and_then(|identity| start_guest(identity, &options, sink, output))
                .map(Live::new);
            let session = match started {
                Ok(_) | Err(_) if cancel.load(Ordering::Relaxed) => {
                    if let Ok(mut session) = started {
                        session.close();
                    }
                    feed.close();
                    return;
                }
                Ok(session) => session,
                Err(err) => {
                    tracing::warn!(error = %err, "could not join the room");
                    feed.close();
                    notify(Message::Event(match err {
                        crate::remote::JoinError::Refused(failure) => Event::JoinFailed(failure),
                        crate::remote::JoinError::Other(text) => Event::GuestStarted(Err(text)),
                    }));
                    return;
                }
            };
            tracing::info!("in the room");
            let controls = GuestControls {
                input: session.input(),
                audio: session.audio(),
                push_to_talk: options.audio.ptt.clone(),
            };
            let events = session.events();
            let session = Arc::new(Mutex::new(session));
            let old = lock(&slot).replace(GuestRun {
                session: Arc::clone(&session),
                controls: controls.clone(),
            });
            if let Some(old) = old {
                close_detached(old.session);
            }
            notify(Message::Event(Event::GuestStarted(Ok(Arc::clone(&feed)))));
            let stats_notify = Arc::clone(&notify);
            let stats_session = Arc::downgrade(&session);
            let stats_feed = Arc::clone(&feed);
            let poller = thread::Builder::new()
                .name("coroom-estadisticas".into())
                .spawn(move || {
                    while let Some(session) = stats_session.upgrade() {
                        let (finished, summary) = {
                            let session = lock(&session);
                            (session.is_finished(), session.summary())
                        };
                        if finished {
                            return;
                        }
                        stats_notify(Message::Event(Event::GuestStats(Box::new(stats(
                            summary,
                            &controls,
                            &stats_feed,
                        )))));
                        drop(session);
                        thread::sleep(GUEST_STATS_PERIOD);
                    }
                });
            drop(poller);
            let reason = forward_events(events, &notify, Event::Guest, &session, "guest");
            drop(take_if(&slot, |run| Arc::ptr_eq(&run.session, &session)));
            let summary = lock(&session).summary();
            *lock(&result) = Some(Ended::new(
                summary,
                reason.as_ref().map(SessionError::to_string),
            ));
            close_detached(session);
            feed.close();
            tracing::info!(
                reason = reason
                    .as_ref()
                    .map_or_else(|| "normal close".to_owned(), SessionError::to_string),
                "out of the room"
            );
            notify(Message::Event(Event::GuestEnded(
                reason.map(GuestEnd::from),
            )));
        });
    }

    pub fn start_probe(&mut self, options: ProbeOptions) -> Arc<VideoFeed> {
        let feed = self.feed(self.importer.clone());
        let ledger = Arc::new(LatencyLedger::new());
        let sink = Box::new(FeedSink::new(Arc::clone(&feed)));
        match start_pipeline_with(&options, sink, Arc::clone(&ledger), self.output.clone()) {
            Ok(pipeline) => {
                *lock(&self.local) = Some(LocalRun {
                    pipeline: Some(pipeline),
                    ledger: Arc::clone(&ledger),
                });
                (self.notify)(Message::Event(Event::GuestStarted(Ok(Arc::clone(&feed)))));
                let local = Arc::clone(&self.local);
                let stats_feed = Arc::clone(&feed);
                self.spawn("probe", move |notify| {
                    loop {
                        let finished = lock(&local)
                            .as_ref()
                            .and_then(|run| run.pipeline.as_ref())
                            .map(|pipeline| (pipeline.is_finished(), pipeline.failure()));
                        let Some((finished, failure)) = finished else {
                            return;
                        };
                        if finished {
                            notify(Message::Event(Event::GuestEnded(failure.map(|err| {
                                tracing::warn!(error = %err, "the test stopped");
                                GuestEnd::other(t!("backend-test-stopped-err", path = log_path()))
                            }))));
                            return;
                        }
                        let summary = ledger.summary();
                        notify(Message::Event(Event::GuestStats(Box::new(Stats {
                            summary,
                            allowed: Default::default(),
                            mic_muted: false,
                            game_muted: false,
                            voice: false,
                            speaking: false,
                            audio_status: t!("backend-without-audio-in-test-local").to_owned(),
                            window_copies: stats_feed.cpu_copies(),
                        }))));
                        thread::sleep(GUEST_STATS_PERIOD);
                    }
                });
            }
            Err(err) => {
                feed.close();
                (self.notify)(Message::Event(Event::GuestStarted(Err(err))));
            }
        }
        feed
    }

    pub fn finish_probe(&mut self) -> Option<Ended> {
        let mut run = lock(&self.local).take()?;
        let pipeline = run.pipeline.take()?;
        let failure = pipeline.failure();
        let summary = pipeline.stop();
        drop(run.ledger);
        Some(Ended {
            summary: Some(summary),
            error: failure.map(|err| {
                tracing::warn!(error = %err, "the test stopped");
                t!("backend-test-stopped-err", path = log_path())
            }),
        })
    }
}
