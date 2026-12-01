use super::*;

impl Backend {
    pub(crate) fn execute_guest(&mut self, effect: Effect, app: &App) {
        let account = app
            .account
            .as_ref()
            .map(|account| account_options(&account.server));
        match effect {
            Effect::SetPermissions(guest, permissions) => {
                if let Some(session) = lock(&self.host).clone()
                    && let Err(err) = lock(&session).set_permissions(guest, permissions)
                {
                    (self.notify)(Message::Event(session_failed(&err)));
                }
            }
            Effect::Kick(guest) => {
                if let Some(session) = lock(&self.host).clone()
                    && let Err(err) = lock(&session).kick(guest)
                {
                    (self.notify)(Message::Event(session_failed(&err)));
                }
            }
            Effect::PauseInput(paused) => {
                if let Some(session) = lock(&self.host).clone()
                    && let Err(err) = lock(&session).set_paused(paused)
                {
                    (self.notify)(Message::Event(session_failed(&err)));
                }
            }
            Effect::Invite(user) => {
                if let Some(session) = lock(&self.host).clone()
                    && let Err(err) = lock(&session).invite(user)
                {
                    (self.notify)(Message::Event(session_failed(&err)));
                }
            }
            Effect::AskToJoin(user) => {
                let sent = self.lobby.as_ref().is_some_and(|lobby| {
                    lobby
                        .commands
                        .send(SignalMessage::JoinRequest { to_user: user })
                        .is_ok()
                });
                if !sent {
                    (self.notify)(Message::Event(Event::JoinRequestFailed {
                        message: t!("backend-without-connection-for-ask-join").to_owned(),
                    }));
                }
            }
            Effect::DeclineJoin(user) => {
                if let Some(session) = lock(&self.host).clone()
                    && let Err(err) = lock(&session).decline_join(user)
                {
                    (self.notify)(Message::Event(session_failed(&err)));
                }
            }
            Effect::Join(code) => {
                if let Some(options) = account {
                    let join = join_options(&options, &app.settings, code);
                    self.start_join(None, join);
                }
            }
            Effect::Leave => {
                let run = lock(&self.guest).take();
                if let Some(run) = run {
                    tracing::info!("leaving the room");
                    close_detached(run.session);
                } else if let Some(cancel) = self.join_cancel.take() {
                    cancel.store(true, Ordering::Relaxed);
                    (self.notify)(Message::Event(Event::GuestEnded(None)));
                }
            }
            Effect::Reconnect => {
                if let Some(run) = lock(&self.guest).as_ref()
                    && let Err(err) = lock(&run.session).reconnect()
                {
                    (self.notify)(Message::Event(session_failed(&err)));
                }
            }
            Effect::ToggleMic => {
                if let Some(controls) = self.guest_controls() {
                    controls.audio.toggle_mic();
                }
            }
            Effect::ToggleGameAudio => {
                if let Some(controls) = self.guest_controls() {
                    controls.audio.toggle_game();
                }
            }
            Effect::SetVideoPaused(paused) => {
                if let Some(run) = lock(&self.guest).as_ref()
                    && let Err(err) = lock(&run.session).set_video_paused(paused)
                {
                    (self.notify)(Message::Event(session_failed(&err)));
                }
            }
            effect => self.execute_system(effect, app),
        }
    }
}
