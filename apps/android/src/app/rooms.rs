use super::*;

impl App {
    pub fn guest(&self) -> Option<Arc<Guest>> {
        lock(&self.guest).clone()
    }

    pub fn devices(&self) -> &Arc<Devices> {
        &self.devices
    }

    pub(super) fn join(self: &Arc<Self>, join: Join) -> Result<(), Failure> {
        if join.code.trim().is_empty() {
            return Err(Failure::unknown("the room code is missing"));
        }
        self.drop_guest();
        let session = {
            let mut room = lock(&self.room);
            *room += 1;
            self.updates.set_room_open(true, &self.emitter());
            *room
        };
        let settings = *lock(&self.settings);
        let request = JoinRequest {
            code: join.code,
            server: join.server,
            mic: join.mic,
            mic_muted: settings.join_muted,
            game_volume: settings.game_volume,
        };
        let app = Arc::clone(self);
        thread::Builder::new()
            .name("coroom-join".to_owned())
            .spawn(move || {
                let emit_app = Arc::clone(&app);
                let emit: guest::Emit = Arc::new(move |event| {
                    if matches!(event, UiEvent::Ended { .. }) {
                        emit_app.room_closed(Some(session));
                    }
                    emit_app.emit(event);
                });
                match Guest::join(&app.store, &app.devices, &request, Arc::clone(&emit)) {
                    Ok(guest) => *lock(&app.guest) = Some(guest),
                    Err(failure) => {
                        tracing::warn!(error = %failure, "could not join the room");
                        emit(UiEvent::Ended {
                            error: Some(failure.sentence),
                        });
                    }
                }
            })
            .map_err(|err| Failure::unknown(format!("could not join the room: {err}")))?;
        Ok(())
    }

    pub fn leave(&self) {
        self.room_closed(None);
        self.drop_guest();
    }

    pub(super) fn drop_guest(&self) {
        let guest = lock(&self.guest).take();
        if let Some(guest) = guest {
            guest.leave();
        }
    }

    pub fn pad_added(&self, device_id: i32, key: PadKey) {
        {
            let mut pads = lock(&self.devices.pads);
            pads.retain(|(id, _)| *id != device_id);
            pads.push((device_id, key.clone()));
        }
        if let Some(guest) = self.guest() {
            guest.pad_added(device_id, key);
        }
    }

    pub fn pad_removed(&self, device_id: i32) {
        lock(&self.devices.pads).retain(|(id, _)| *id != device_id);
        if let Some(guest) = self.guest() {
            guest.pad_removed(device_id);
        }
    }

    pub(super) fn avatar(&self, request: &Avatar) -> Result<Option<std::path::PathBuf>, Failure> {
        let cache = AvatarCache::in_data_dir(self.store.dir());
        cache
            .get_or_fetch(request.user, request.version, || {
                let options = ServerOptions {
                    server: request.server.clone(),
                    trust_fingerprint: None,
                    tcp_port: None,
                };
                let session = account::session(&self.store, &options)?;
                let mut downloaded = Err("the server did not answer for the avatar".to_owned());
                account::download_avatars(&session, &[request.user], |_, result| {
                    downloaded = result;
                })?;
                downloaded
            })
            .map_err(Failure::from)
    }

    pub(super) fn session(&self, text: &str) -> Result<account::Session, Failure> {
        let server: Server = args(text)?;
        Ok(account::session(&self.store, &server.options())?)
    }
}
