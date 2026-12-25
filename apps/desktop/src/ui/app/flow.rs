use super::*;

impl App {
    pub fn settings_changed(&mut self) -> Vec<Effect> {
        self.settings_dirty.get_or_insert(self.now);
        Vec::new()
    }

    pub fn flush_settings(&mut self) -> Option<Effect> {
        self.settings_dirty.take().map(|_| Effect::SaveSettings)
    }

    pub fn toast(&mut self, tone: Tone, text: impl Into<String>) {
        if tone == Tone::Error {
            coroom_ui::sound::cue(coroom_ui::sound::Cue::Error);
        }
        let id = self.next_toast;
        self.next_toast += 1;
        self.toasts.push(Toast {
            id,
            tone,
            text: text.into(),
            shown_at: self.now,
            leaving_at: None,
        });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    pub fn update(&mut self, message: Message) -> Vec<Effect> {
        let had_overlay = self.overlay_open();
        let (screen, page) = (self.screen, self.page);
        let sharing = self.sharing_screen();
        let handing_to = self.host.handoff.as_ref().map(|(_, name)| name.clone());
        let back = matches!(message, Message::Shortcut(Shortcut::Back));
        let mut effects = self.reduce(message);
        effects.extend(chat::due(self));
        let room = self.room_open();
        if room != self.update.updater.room_open() {
            let commands = self.update.updater.set_room_open(room);
            effects.extend(self.update_commands(commands));
        }
        match (had_overlay, self.overlay_open()) {
            (false, true) => {
                self.overlay_since = Some(self.now);
                coroom_ui::sound::cue(coroom_ui::sound::Cue::Open);
            }
            (true, false) => {
                self.overlay_since = None;
                coroom_ui::sound::cue(coroom_ui::sound::Cue::Close);
            }
            (_, false) => self.overlay_since = None,
            _ => {}
        }
        if self.screen == Screen::Main && self.page != page {
            self.page_change = Some(PageChange {
                at: self.now,
                from_below: self.page.order() > page.order(),
            });
            let from_room = screen == Screen::Guest && self.guest.is_some();
            if (screen == Screen::Main || from_room) && !back {
                self.history.retain(|known| *known != page);
                self.history.push(page);
                if self.history.len() > HISTORY {
                    self.history.remove(0);
                }
            }
        }
        if self.account.is_none() {
            self.history.clear();
        }
        if !sharing && self.sharing_screen() {
            self.live_since = Some(self.now);
        } else if !self.sharing_screen() {
            self.live_since = None;
        }
        self.role_changed(screen, handing_to);
        effects
    }

    pub(crate) fn role_changed(&mut self, screen: Screen, handing_to: Option<String>) {
        match (screen, self.screen) {
            (Screen::Guest, Screen::Main) if self.guest.is_none() && self.host.room.is_some() => {
                self.toast(Tone::Success, t!("app-now-you-are-host"));
            }
            (Screen::Main, Screen::Guest) if self.guest.is_some() => {
                if let Some(name) = handing_to {
                    self.toast(Tone::Info, t!("app-now-you-are-guest", name = name));
                }
            }
            _ => {}
        }
    }

    pub(crate) fn page_entered(&self) -> f32 {
        let Some(change) = self.page_change else {
            return 1.0;
        };
        let token = coroom_ui::motion::Token::Screen;
        let duration = self.motion().duration(token);
        if duration.is_zero() {
            return 1.0;
        }
        let t = (self.now.duration_since(change.at).as_secs_f32() / duration.as_secs_f32())
            .clamp(0.0, 1.0);
        if t >= 1.0 {
            1.0
        } else {
            token.easing().value(t)
        }
    }

    pub fn page_offset(&self) -> f32 {
        let entered = self.page_entered();
        if entered >= 1.0 {
            return 0.0;
        }
        let distance = self.motion().slide(coroom_ui::tokens::motion::SLIDE);
        let side = match self.page_change {
            Some(PageChange {
                from_below: false, ..
            }) => -1.0,
            _ => 1.0,
        };
        side * distance * (1.0 - entered)
    }

    pub fn live_pulse(&self) -> Option<f32> {
        let since = self.live_since?;
        let duration = self.motion().duration(coroom_ui::motion::Token::Moment);
        if duration.is_zero() || self.motion().is_reduced() {
            return None;
        }
        let t = self.now.duration_since(since).as_secs_f32() / duration.as_secs_f32();
        (t < 1.0).then_some(t.max(0.0))
    }

    pub(crate) fn overlay_open(&self) -> bool {
        self.dialog.is_some() || self.diagnostics.open || self.chat.pictures.viewer.is_some()
    }

    pub(crate) fn overlay_shown(&self) -> f32 {
        let Some(since) = self.overlay_since else {
            return 1.0;
        };
        let token = coroom_ui::motion::Token::Panel;
        let duration = self.motion().duration(token);
        if duration.is_zero() {
            return 1.0;
        }
        let t =
            (self.now.duration_since(since).as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0);
        if t >= 1.0 {
            1.0
        } else {
            token.easing().value(t)
        }
    }
}
