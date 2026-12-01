use super::*;
use iced_widget::column;

impl App {
    pub fn server_badge_text(&self) -> String {
        let host = self
            .account
            .as_ref()
            .map(AccountInfo::host)
            .unwrap_or_default();
        if self.update.protocol.is_some() {
            return t!("app-host-incompatible", host = host);
        }
        match (self.server_online(), self.server_status.rtt_ms) {
            (Some(false), _) => t!("app-host-without-connection", host = host),
            (_, Some(rtt)) => t!("app-host-rtt-ms", host = host, rtt = rtt.round() as u64),
            _ => t!("app-host-checking", host = host),
        }
    }

    pub fn server_online(&self) -> Option<bool> {
        let lost = self.host.alerting.alert.is_some_and(|alert| {
            matches!(
                alert,
                host::HostAlert::ServerLost | host::HostAlert::ServerUnreachable
            )
        });
        if lost {
            Some(false)
        } else {
            self.server_status.online
        }
    }

    pub fn server_tone(&self) -> Tone {
        if self.update.protocol.is_some() {
            return Tone::Warning;
        }
        match self.server_online() {
            Some(true) => Tone::Success,
            Some(false) | None => Tone::Neutral,
        }
    }

    pub fn server_badge<'a>(&self) -> Element<'a, Message> {
        let tone = self.server_tone();
        let answering = self.server_online() != Some(false) && self.update.protocol.is_none();
        match self.server_status.rtt_ms.filter(|_| answering) {
            None => ui::status_badge(tone, self.server_badge_text()),
            Some(rtt) => {
                let host = self
                    .account
                    .as_ref()
                    .map(AccountInfo::host)
                    .unwrap_or_default();
                let line = row![
                    ui::one_line(
                        t!("app-host-separator", host = host.as_str()),
                        ui::badge_text
                    ),
                    ui::count_after(
                        ui::badge_text,
                        rtt,
                        |rtt| t!("app-rtt-ms", rtt = rtt.round() as u64),
                        &[],
                    ),
                ]
                .spacing(4)
                .align_y(Alignment::Center);
                ui::status_badge_steady(tone, line, [], true)
            }
        }
    }

    pub(crate) fn headerbar(&self) -> Element<'_, Message> {
        use coroom_ui::style::ContainerClass;
        use iced_widget::button;
        let title = if self.page == Page::Host && self.host.room.is_some() {
            ui::heading(self.page_title())
        } else {
            ui::title(self.page_title())
        };
        let mut left = row![title]
            .spacing(coroom_ui::tokens::space::S)
            .align_y(Alignment::Center);
        if let Some(subtitle) = self.page_subtitle() {
            left = left.push(ui::secondary(subtitle));
        }
        let server = ui::with_tooltip(
            button(self.server_badge())
                .padding(0)
                .class(coroom_ui::style::ButtonClass::Flat)
                .on_press(Message::Diagnostics(diagnostics::Msg::Open)),
            t!("app-open-diagnostics"),
        );
        container(
            row![left, ui::fill(), server]
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(Padding::from([0.0, coroom_ui::tokens::space::L]))
        .center_y(Length::Fixed(HEADERBAR_HEIGHT))
        .class(ContainerClass::Headerbar)
        .into()
    }

    pub fn own_lamp(&self) -> Option<Tone> {
        match self.server_online() {
            Some(true) => Some(Tone::Success),
            Some(false) => Some(Tone::Neutral),
            None => None,
        }
    }

    pub(crate) fn guest_rail(&self) -> Element<'_, Message> {
        container(column![
            iced_widget::Space::new().height(Length::Fixed(1.0)),
            self.rail(),
        ])
        .height(Length::Fill)
        .class(coroom_ui::style::ContainerClass::Sidebar)
        .into()
    }
}
