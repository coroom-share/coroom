use super::*;

impl App {
    pub fn new(settings: Settings, system: SystemAppearance, fonts: Fonts, now: Instant) -> Self {
        let login = login::State::new(&settings);
        let update = UpdateState::new(crate::update::channel(), settings.updates.auto);
        let mut app = Self {
            theme: Theme::new(Mode::Light, Accent::Blue, fonts),
            dark: Palette::new(Mode::Dark, Accent::Blue),
            settings,
            system,
            fonts,
            screen: Screen::Login,
            page: Page::Home,
            page_change: None,
            history: Vec::new(),
            window: iced_core::Size::new(1180.0, 780.0),
            scale: 1.0,
            live_since: None,
            account: None,
            friends: Load::Idle,
            usage: None,
            invitations: Vec::new(),
            own_rooms: Vec::new(),
            login,
            home: home::State::default(),
            friends_page: friends::State::default(),
            host: host::State::default(),
            guest: None,
            settings_page: settings_screen::State::default(),
            controllers: None,
            readiness: readiness::State::default(),
            account_page: account::State::default(),
            diagnostics: diagnostics::State::default(),
            chat: chat::State::default(),
            notify: notify::State::default(),
            avatars: avatars::Store::default(),
            server_status: ServerStatus::default(),
            toasts: Vec::new(),
            next_toast: 1,
            settings_dirty: None,
            dialog: None,
            account_menu: false,
            fullscreen: false,
            window_hidden: false,
            now,
            ui_draws: crate::ui::pacing::DrawTimes::default(),
            overlay_since: None,
            probe: false,
            version: env!("CARGO_PKG_VERSION"),
            update,
            video_support: None,
            carried_mute: None,
        };
        app.refresh_theme();
        app
    }

    pub(crate) fn reduce(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Tick => {
                let toast_life = coroom_ui::tokens::motion::TOAST;
                let now = self.now;
                let exit = self.toast_exit();
                for toast in &mut self.toasts {
                    if toast.leaving_at.is_none()
                        && now.duration_since(toast.shown_at) >= toast_life
                    {
                        toast.leaving_at = Some(now);
                    }
                }
                self.toasts.retain(|toast| {
                    toast
                        .leaving_at
                        .is_none_or(|at| now.duration_since(at) < exit)
                });
                if let Some(guest) = &mut self.guest {
                    guest.tick(now);
                }
                let mut effects = Vec::new();
                if self.update.next_check.is_some_and(|at| at <= now) {
                    self.update.next_check = None;
                    effects.extend(self.check_updates(false));
                }
                if self
                    .settings_dirty
                    .is_some_and(|since| now.duration_since(since) >= SETTINGS_SAVE_DELAY)
                {
                    self.settings_dirty = None;
                    effects.push(Effect::SaveSettings);
                }
                self.chat.tick(now);
                effects.extend(chat::advance(self));
                home::tick(self);
                host::tick(self);
                effects.extend(host::alert_tick(self));
                effects.extend(settings_screen::tick(self));
                if self.page == Page::Host
                    && self.screen == Screen::Main
                    && self.host.refresh_due(now)
                {
                    effects.extend(host::refresh(self));
                }
                effects
            }
            Message::Navigate(page) => self.navigate(page),
            Message::Shortcut(shortcut) => self.shortcut(shortcut),
            Message::FullscreenChanged(fullscreen) => {
                self.fullscreen = fullscreen;
                Vec::new()
            }
            Message::PointerMoved => {
                if let Some(guest) = &mut self.guest {
                    guest.pointer_moved(self.now);
                }
                Vec::new()
            }
            Message::CloseDialog => match self.dialog.take() {
                Some(Dialog::HandoffOffered { .. }) => vec![Effect::ReplyHandoff(None)],
                _ => Vec::new(),
            },
            Message::ConfirmDialog => self.confirm_dialog(),
            Message::DismissToast(id) => {
                let now = self.now;
                if let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) {
                    toast.leaving_at.get_or_insert(now);
                }
                if self.toast_exit().is_zero() {
                    self.toasts.retain(|toast| toast.leaving_at.is_none());
                }
                Vec::new()
            }
            Message::Copy(text) => {
                self.toast(Tone::Success, t!("app-copied-clipboard"));
                vec![Effect::Copy(text)]
            }
            Message::OpenUrl(url) => vec![Effect::OpenUrl(url)],
            Message::System(system) => {
                self.system = system;
                self.refresh_theme();
                Vec::new()
            }
            Message::SignOut => {
                self.account_menu = false;
                self.dialog = Some(Dialog::SignOut);
                Vec::new()
            }
            Message::SwitchServer => {
                self.account_menu = false;
                if self.host.is_open() {
                    self.dialog = Some(Dialog::SwitchServerWhileHosting);
                    return Vec::new();
                }
                self.switch_server()
            }
            Message::Login(msg) => login::update(self, msg),
            Message::Home(msg) => home::update(self, msg),
            Message::Friends(msg) => friends::update(self, msg),
            Message::Host(msg) => host::update(self, msg),
            Message::Guest(msg) => guest::update(self, msg),
            Message::Settings(msg) => settings_screen::update(self, msg),
            Message::Controllers(msg) => controllers::update(self, msg),
            Message::Readiness(msg) => readiness::update(self, msg),
            Message::Account(msg) => account::update(self, msg),
            Message::Avatar(msg) => avatars::update(self, msg),
            Message::Diagnostics(msg) => diagnostics::update(self, msg),
            Message::Chat(msg) => chat::update(self, msg),
            Message::Update(msg) => updates::update(self, msg),
            Message::WindowFocused(focused) => {
                let mut effects = chat::update(self, chat::Msg::WindowFocused(focused));
                if focused && self.screen == Screen::Main && self.page == Page::Home {
                    effects.extend(readiness::refresh(self));
                }
                effects
            }
            Message::WindowOccluded(hidden) => {
                self.window_hidden = hidden;
                self.preview_visibility().into_iter().collect()
            }
            Message::Event(event) => {
                if avatars::retry_trigger(self, &event) {
                    self.avatars.retry_unreachable();
                }
                let mut effects = self.event(event);
                effects.extend(avatars::requests(self));
                effects
            }
        }
    }
}
