use super::*;

impl App {
    pub(crate) fn navigate(&mut self, page: Page) -> Vec<Effect> {
        self.account_menu = false;
        self.chat.pictures.viewer = None;
        let mut effects = Vec::new();
        if self.in_room_as_guest() && self.screen != Screen::Login {
            if page == Page::Host && self.host.room.is_none() {
                return self.return_to_room();
            }
            if self.screen == Screen::Guest {
                effects.extend(self.leave_room_view());
            }
        }
        if self.screen != Screen::Main {
            return effects;
        }
        self.page = page;
        match page {
            Page::Home | Page::Friends if !self.friends.is_loading() => {
                self.friends = match std::mem::take(&mut self.friends) {
                    Load::Loaded(friends) => Load::Loaded(friends),
                    _ => Load::Loading,
                };
                effects.push(Effect::LoadFriends);
            }
            Page::Settings => effects.extend(settings_screen::on_open(self)),
            Page::Host if !self.host.refreshing => effects.extend(host::refresh(self)),
            Page::Account => effects.extend(account::on_open(self)),
            _ => {}
        }
        if page == Page::Home {
            effects.extend(crate::ui::readiness::refresh(self));
        }
        effects.extend(self.preview_visibility());
        effects
    }

    pub(crate) fn return_to_room(&mut self) -> Vec<Effect> {
        let now = self.now;
        self.screen = Screen::Guest;
        self.page = Page::Host;
        if let Some(guest) = self.guest.as_mut() {
            guest.pointer_moved(now);
        }
        if self.chat.open {
            self.chat.unread = 0;
            self.chat.bubbles.clear();
        }
        self.preview_visibility().into_iter().collect()
    }

    pub(crate) fn leave_room_view(&mut self) -> Vec<Effect> {
        self.screen = Screen::Main;
        let mut effects = Vec::new();
        if let Some(guest) = self.guest.as_mut() {
            guest.sound_menu = false;
            if guest.immersive {
                effects.push(Effect::SetImmersive(false));
            }
        }
        if std::mem::take(&mut self.chat.composing) {
            effects.push(Effect::FocusChat(false));
        }
        effects
    }

    pub fn preview_visible(&self) -> bool {
        self.screen == Screen::Main && self.page == Page::Host && !self.window_hidden
    }

    pub fn preview_visibility(&self) -> Option<Effect> {
        self.host
            .is_open()
            .then(|| Effect::PreviewVisible(self.preview_visible()))
    }

    pub(crate) fn switch_server(&mut self) -> Vec<Effect> {
        let mut effects = vec![Effect::StopLobby];
        if self.host.is_open() {
            effects.push(Effect::StopHost);
        }
        self.screen = Screen::Login;
        self.login.step = login::Step::Servers;
        self.login.error = None;
        effects
    }

    pub fn in_room_as_guest(&self) -> bool {
        self.guest.is_some() && !self.probe
    }

    pub fn away_from_room(&self) -> bool {
        self.in_room_as_guest() && self.screen == Screen::Main
    }

    pub(crate) fn back(&mut self) -> Vec<Effect> {
        if self.overlay_open() {
            return Vec::new();
        }
        match self.screen {
            Screen::Login => login::back(self),
            Screen::Main => {
                let page = self.page;
                while let Some(previous) = self.history.pop() {
                    if previous != page {
                        return self.navigate(previous);
                    }
                }
                if page == Page::Home {
                    Vec::new()
                } else {
                    self.navigate(Page::Home)
                }
            }
            Screen::Guest => Vec::new(),
        }
    }

    pub(crate) fn confirm_dialog(&mut self) -> Vec<Effect> {
        let Some(dialog) = self.dialog.take() else {
            return Vec::new();
        };
        match dialog {
            Dialog::RemoveFriend { user, .. } => vec![Effect::RemoveFriend(user)],
            Dialog::Kick { guest, .. } => vec![Effect::Kick(guest)],
            Dialog::StopSharing => {
                self.host.stopping = true;
                vec![Effect::StopHost]
            }
            Dialog::Leave => guest::leave(self),
            Dialog::SignOut => {
                let mut effects = vec![Effect::StopLobby];
                if self.host.is_open() {
                    effects.push(Effect::StopHost);
                }
                effects.extend(self.flush_settings());
                effects.push(Effect::SignOut);
                effects
            }
            Dialog::QuitWhileHosting => {
                let mut effects = vec![Effect::StopHost];
                effects.extend(self.flush_settings());
                effects.push(Effect::Quit);
                effects
            }
            Dialog::QuitWhileGuest => {
                let mut effects = guest::leave(self);
                effects.extend(self.flush_settings());
                effects.push(Effect::Quit);
                effects
            }
            Dialog::SwitchServerWhileHosting => self.switch_server(),
            Dialog::ForgetServer { url, .. } => login::forget(self, url),
            Dialog::RevokeDevice { device, .. } => vec![Effect::RevokeDevice(device)],
            Dialog::OfferHandoff { guest, name } => host::offer_handoff(self, guest, name),
            Dialog::HandoffOffered { .. } => host::accept_handoff(self),
            Dialog::SessionEnded { .. } => guest::close(self),
            Dialog::SafetyNumber { .. } => Vec::new(),
        }
    }
}
