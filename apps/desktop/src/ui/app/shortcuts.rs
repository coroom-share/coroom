use super::*;

impl App {
    pub(crate) fn shortcut(&mut self, shortcut: Shortcut) -> Vec<Effect> {
        match shortcut {
            Shortcut::Quit => {
                if self.host.is_open() {
                    self.dialog = Some(Dialog::QuitWhileHosting);
                    Vec::new()
                } else if self.in_room_as_guest() {
                    self.dialog = Some(Dialog::QuitWhileGuest);
                    Vec::new()
                } else {
                    let mut effects = Vec::new();
                    effects.extend(self.flush_settings());
                    effects.push(Effect::Quit);
                    effects
                }
            }
            Shortcut::Settings => {
                if self.screen == Screen::Main || self.in_room_as_guest() {
                    self.navigate(Page::Settings)
                } else {
                    Vec::new()
                }
            }
            Shortcut::Fullscreen => vec![Effect::SetFullscreen(!self.fullscreen)],
            Shortcut::Go(page) => {
                if (self.screen == Screen::Main || self.in_room_as_guest()) && self.dialog.is_none()
                {
                    self.navigate(page)
                } else {
                    Vec::new()
                }
            }
            Shortcut::Back => self.back(),
            Shortcut::Escape => {
                if self.dialog.take().is_some() {
                    return Vec::new();
                }
                if self.diagnostics.open {
                    return diagnostics::update(self, diagnostics::Msg::Close);
                }
                if self.account_menu {
                    self.account_menu = false;
                    return Vec::new();
                }
                if self.chat.pictures.viewer.is_some() {
                    return chat::update(self, chat::Msg::Picture(chat::PictureMsg::Close));
                }
                if self.chat.takes_escape() {
                    return chat::update(self, chat::Msg::Escape);
                }
                if self.screen == Screen::Main
                    && self.page == Page::Friends
                    && self.friends_page.adding
                {
                    return friends::update(self, friends::Msg::ToggleAdd);
                }
                if let Some(guest) = self.guest.as_mut()
                    && self.screen == Screen::Guest
                    && guest.sound_menu
                {
                    guest.sound_menu = false;
                    return Vec::new();
                }
                if self.fullscreen {
                    return vec![Effect::SetFullscreen(false)];
                }
                if self.screen == Screen::Guest {
                    if self.probe {
                        return vec![Effect::Quit];
                    }
                    self.dialog = Some(Dialog::Leave);
                }
                Vec::new()
            }
        }
    }

    pub(crate) fn event(&mut self, event: Event) -> Vec<Effect> {
        home::on_event(self, &event);
        let sounds = notify::on_event(self, &event);
        let mut effects = self.dispatch_event(event);
        effects.extend(sounds);
        effects
    }
}
