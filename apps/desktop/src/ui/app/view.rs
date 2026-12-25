use super::*;
use iced_widget::column;

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        let content: Element<'_, Message> = match self.screen {
            Screen::Login => login::view(self),
            Screen::Guest => match &self.guest {
                Some(state) => {
                    let shown = guest::rail_shown(self);
                    let night = self.video_in_front().then_some(self.dark);
                    row![
                        ui::slot(shown.then(|| Night::over(self.guest_rail(), night))),
                        ui::slot(shown.then(|| Night::over(iced_widget::rule::vertical(1), night))),
                        guest::view(self, state),
                    ]
                    .height(Length::Fill)
                    .into()
                }
                None => login::view(self),
            },
            Screen::Main => self.shell(),
        };
        let root_class = if self.video_in_front() {
            coroom_ui::style::ContainerClass::Transparent
        } else {
            coroom_ui::style::ContainerClass::Window
        };
        let content = container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .class(root_class);
        let viewer = chat::viewer(self).map(|viewer| Night::over(viewer, Some(self.dark)));
        let content = iced_widget::stack![content, ui::slot(viewer)];
        let toasts = self
            .toasts
            .iter()
            .map(|toast| self.toast_view(toast))
            .collect();
        let with_toasts = ui::with_toasts(content, toasts);
        let (overlay, dismiss) = match &self.dialog {
            Some(dialog) => (Some(self.dialog_view(dialog)), Message::CloseDialog),
            None if self.diagnostics.open => (
                Some(diagnostics::view(self)),
                Message::Diagnostics(diagnostics::Msg::Close),
            ),
            None => (None, Message::CloseDialog),
        };
        let slide = self.motion().slide(coroom_ui::tokens::space::S);
        ui::modal(with_toasts, overlay, dismiss, self.overlay_shown(), slide)
    }

    pub(crate) fn toast_view<'a>(&self, toast: &'a Toast) -> Element<'a, Message> {
        use coroom_ui::animate::{Collapse, Shift};
        use coroom_ui::motion::{EXIT_EASING, Easing, Token};

        let motion = self.motion();
        let progress = |since: Instant, duration: Duration, easing: Easing| {
            if duration.is_zero() {
                return 1.0;
            }
            let t = (self.now.duration_since(since).as_secs_f32() / duration.as_secs_f32())
                .clamp(0.0, 1.0);
            if t >= 1.0 { 1.0 } else { easing.value(t) }
        };
        let entered = progress(
            toast.shown_at,
            motion.duration(Token::Panel),
            Easing::EaseOutBack,
        );
        let left = toast
            .leaving_at
            .map_or(0.0, |at| progress(at, self.toast_exit(), EXIT_EASING));
        let offset = iced_core::Vector::new(
            motion.slide(coroom_ui::tokens::space::XL) * left,
            motion.slide(coroom_ui::tokens::space::L) * (1.0 - entered),
        );
        let toast = container(ui::toast(toast.tone, toast.text.as_str()))
            .padding(Padding::from([coroom_ui::tokens::space::XS / 2.0, 0.0]));
        Shift::new(Collapse::new(toast, 1.0 - left), offset).into()
    }

    pub(crate) fn toast_exit(&self) -> Duration {
        self.motion().exit_duration(coroom_ui::motion::Token::Panel)
    }

    pub(crate) fn shell(&self) -> Element<'_, Message> {
        use coroom_ui::animate::Shift;
        let page: Element<'_, Message> = match self.page {
            Page::Home => home::view(self),
            Page::Friends => friends::view(self),
            Page::Host => host::view(self),
            Page::Settings => settings_screen::view(self),
            Page::Account => account::view(self),
        };
        let page = container(Shift::new(
            container(page)
                .id(iced_widget::Id::new(PAGE_ID))
                .width(Length::Fill)
                .height(Length::Fill),
            iced_core::Vector::new(0.0, self.page_offset()),
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true);
        column![
            iced_widget::rule::horizontal(1),
            row![
                self.rail(),
                iced_widget::rule::vertical(1),
                column![self.headerbar(), iced_widget::rule::horizontal(1), page]
                    .width(Length::Fill)
                    .height(Length::Fill),
            ]
            .height(Length::Fill)
        ]
        .height(Length::Fill)
        .into()
    }

    pub fn page_title(&self) -> &'static str {
        match self.page {
            Page::Home => t!("app-home"),
            Page::Friends => t!("app-friends"),
            Page::Host if self.host.is_open() => t!("app-room"),
            Page::Host => t!("app-share"),
            Page::Settings => t!("app-settings"),
            Page::Account => t!("app-account"),
        }
    }

    pub fn page_subtitle(&self) -> Option<&'static str> {
        match self.page {
            Page::Settings => Some(settings_screen::subtitle()),
            _ => None,
        }
    }
}
