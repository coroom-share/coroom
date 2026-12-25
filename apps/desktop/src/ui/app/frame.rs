use super::*;

impl App {
    pub fn mode(&self) -> Mode {
        match self.settings.appearance.theme {
            ThemeChoice::Light => Mode::Light,
            ThemeChoice::Dark => Mode::Dark,
            ThemeChoice::System => self.system.mode.unwrap_or(Mode::Light),
        }
    }

    pub fn accent(&self) -> Accent {
        let key = self.settings.appearance.accent.as_str();
        if key == "system" {
            self.system.accent.unwrap_or_default()
        } else {
            Accent::from_key(key).unwrap_or_default()
        }
    }

    pub fn motion(&self) -> coroom_ui::motion::Motion {
        self.settings.appearance.motion.apply(self.system.motion())
    }

    pub fn refresh_theme(&mut self) {
        let accent = self.accent();
        self.theme = Theme::new(self.mode(), accent, self.fonts);
        self.dark = Palette::new(Mode::Dark, accent);
    }

    pub fn video_in_front(&self) -> bool {
        self.screen == Screen::Guest
            && self
                .guest
                .as_ref()
                .is_some_and(|guest| guest.phase == guest::Phase::Video)
    }

    pub fn keeps_refresh(&self) -> bool {
        self.fullscreen
            && self.video_in_front()
            && self.guest.as_ref().is_some_and(guest::State::voice_only)
    }

    pub fn hides_pointer(&self) -> bool {
        self.fullscreen
            && self.video_in_front()
            && self
                .guest
                .as_ref()
                .is_some_and(|guest| !guest.bar_visible(self.now))
    }

    pub fn wants_idle_inhibit(&self) -> bool {
        let watching =
            self.video_in_front() && self.guest.as_ref().is_some_and(|guest| !guest.voice_only());
        watching || self.sharing_screen()
    }

    pub fn sharing_screen(&self) -> bool {
        self.host.room.is_some() && self.host.source() != host::SourceChoice::Nothing
    }

    pub fn backdrop(&self) -> iced_core::Color {
        if self.video_in_front() {
            self.theme.palette.video_backdrop.color()
        } else {
            self.theme.background()
        }
    }

    pub fn feeds(&self) -> Vec<Arc<VideoFeed>> {
        let mut feeds = Vec::new();
        if let Some(guest) = &self.guest {
            feeds.push(Arc::clone(&guest.feed));
        }
        if let Some(preview) = self.host.preview() {
            feeds.push(preview);
        }
        feeds
    }

    pub fn animating(&self) -> bool {
        let enter = self.motion().duration(coroom_ui::motion::Token::Panel);
        self.toasts.iter().any(|toast| {
            toast.leaving_at.is_some() || self.now.duration_since(toast.shown_at) < enter
        }) || self.overlay_shown() < 1.0
            || self.page_entered() < 1.0
            || self.live_pulse().is_some()
            || home::animating(self)
            || account::animating(self)
            || friends::animating(self)
            || self.login.probe.is_checking()
            || (self.screen == Screen::Login && (self.login.busy || self.login.restoring))
            || (self.screen == Screen::Guest
                && self
                    .guest
                    .as_ref()
                    .is_some_and(|guest| guest.animating(self.motion())))
            || self.host.starting
            || host::animating(self)
    }

    pub fn next_tick(&self) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut consider = |at: Instant| {
            next = Some(next.map_or(at, |next| next.min(at)));
        };
        for toast in &self.toasts {
            match toast.leaving_at {
                Some(at) => consider(at + self.toast_exit()),
                None => consider(toast.shown_at + coroom_ui::tokens::motion::TOAST),
            }
        }
        if let Some(at) = self.update.next_check {
            consider(at);
        }
        if let Some(at) = self.settings_dirty {
            consider(at + SETTINGS_SAVE_DELAY);
        }
        if let Some(at) = self.chat.next_tick(self.now) {
            consider(at);
        }
        if let Some(at) = chat::next_frame(self) {
            consider(at);
        }
        if let Some(at) = home::next_tick(self) {
            consider(at);
        }
        if let Some(at) = host::next_tick(self) {
            consider(at);
        }
        if let Some(at) = settings_screen::next_tick(self) {
            consider(at);
        }
        if self.page == Page::Host
            && self.screen == Screen::Main
            && let Some(at) = self.host.next_refresh(self.now)
        {
            consider(at);
        }
        if let Some(guest) = &self.guest
            && let Some(at) = guest.next_tick()
        {
            consider(at);
        }
        next
    }
}
