use super::*;

impl App {
    pub(super) fn protocol_rejected(self: &Arc<Self>, server: Option<String>) {
        let Some(url) = server.or_else(|| self.store.last_server()) else {
            return;
        };
        {
            let mut asked = lock(&self.protocol_asked);
            if asked.as_ref() == Some(&url) || self.probing_protocol.swap(true, Ordering::AcqRel) {
                return;
            }
            *asked = Some(url.clone());
        }
        let app = Arc::clone(self);
        let spawned = thread::Builder::new()
            .name("coroom-protocol".to_owned())
            .spawn(move || {
                let probed = account::probe_server(&url, None);
                app.probing_protocol.store(false, Ordering::Release);
                let gap = match probed {
                    Ok(probe) => coroom_session::update::protocol_gap(probe.protocol),
                    Err(err) => {
                        tracing::debug!(error = %err, "the server protocol is unknown");
                        None
                    }
                };
                let Some(gap) = gap else { return };
                let (kind, server, client) = crate::update::gap_kind(gap);
                app.emit(UiEvent::ProtocolMismatch {
                    host: host_of(&url),
                    kind,
                    server,
                    client,
                });
                if kind == "client_older" {
                    app.updates.check_extra(&app.emitter());
                }
            });
        if let Err(err) = spawned {
            self.probing_protocol.store(false, Ordering::Release);
            tracing::warn!(error = %err, "could not ask the server for its protocol");
        }
    }

    pub(super) fn start_lobby(self: &Arc<Self>, options: ServerOptions) {
        self.stop_lobby();
        let stop = Arc::new(AtomicBool::new(false));
        let (outbox, inbox) = mpsc::channel();
        let app = Arc::clone(self);
        let thread_stop = Arc::clone(&stop);
        let server = options.server.clone();
        let spawned = thread::Builder::new()
            .name("coroom-lobby".to_owned())
            .spawn(move || {
                let session = || -> Result<_, String> {
                    let session = account::session(&app.store, &options)?;
                    let (identity, _) = app.store.load_identity()?;
                    Ok((session, identity))
                };
                lobby::run(&session, &thread_stop, &inbox, &mut |event| {
                    match event {
                        lobby::LobbyEvent::ProtocolRejected => {
                            app.protocol_rejected(server.clone());
                        }
                        lobby::LobbyEvent::Online { .. } => *lock(&app.protocol_asked) = None,
                        _ => {}
                    }
                    if let Some(event) = events::from_lobby(event) {
                        app.emit(event);
                    }
                });
            });
        match spawned {
            Ok(thread) => {
                *lock(&self.lobby) = Some(Lobby {
                    stop,
                    outbox,
                    thread,
                });
            }
            Err(err) => tracing::warn!(error = %err, "the waiting room did not start"),
        }
    }

    pub fn stop_lobby(&self) {
        let Some(lobby) = lock(&self.lobby).take() else {
            return;
        };
        lobby.stop.store(true, Ordering::Release);
        let _ = lobby.thread.join();
    }

    pub(super) fn send_lobby(&self, message: SignalMessage) -> Result<(), String> {
        let lobby = lock(&self.lobby);
        let Some(lobby) = lobby.as_ref() else {
            return Err("the waiting room is not open".to_owned());
        };
        lobby
            .outbox
            .send(message)
            .map_err(|_| "the waiting room closed".to_owned())
    }
}
