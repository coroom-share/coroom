use super::*;

impl Backend {
    pub fn save_settings(&mut self, app: &App, blocking: bool) {
        self.join_settings_save();
        let settings = app.settings.clone();
        let path = self.settings_path.clone();
        if blocking {
            if let Err(err) = settings.save(&path) {
                tracing::warn!(error = %err, "could not save the settings on close");
            }
            return;
        }
        self.settings_save = self.spawn_or("settings", Event::Failed, move |notify| {
            if let Err(err) = settings.save(&path) {
                notify(Message::Event(failed(err)));
            }
        });
    }

    pub(crate) fn join_settings_save(&mut self) {
        if let Some(save) = self.settings_save.take() {
            let _ = save.join();
        }
    }

    pub fn shutdown(&mut self) -> Option<Ended> {
        self.join_settings_save();
        self.stop_lobby();
        let host = lock(&self.host).take();
        if let Some(session) = host {
            close_within(SHUTDOWN_WAIT, move || lock(&session).close());
        }
        let run = lock(&self.guest).take();
        let guest = run.and_then(|run| {
            close_within(SHUTDOWN_WAIT, move || {
                let mut session = lock(&run.session);
                let reason = session.end_reason();
                session.close();
                Ended::new(
                    session.summary(),
                    reason.as_ref().map(SessionError::to_string),
                )
            })
        });
        let guest = guest.or_else(|| lock(&self.guest_result).take());
        let result = guest.or_else(|| self.finish_probe());
        if !wait_live_released(SHUTDOWN_WAIT) {
            let segundos = SHUTDOWN_WAIT.as_secs();
            tracing::warn!(segundos, "a session was not released in time");
        }
        result
    }
}
