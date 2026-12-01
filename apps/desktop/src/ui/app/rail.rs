use super::*;

impl App {
    pub(crate) fn rail(&self) -> Element<'_, Message> {
        use coroom_ui::icon::{Icon, icon_with};
        use coroom_ui::style::SvgClass;
        use ui::RailItem;
        let wide = ui::rail_is_wide(self.window.width);
        let glyph = |page: Page, icon: Icon| -> Element<'_, Message> {
            icon_with(
                icon,
                RAIL_ICON,
                if self.page == page {
                    SvgClass::Accent
                } else {
                    SvgClass::Secondary
                },
            )
        };
        let item = |page: Page, icon: Icon, label: &'static str, keys: &'static str| RailItem {
            glyph: glyph(page, icon),
            label: label.to_owned(),
            tip: t!("app-target-shortcut", destino = label, atajo = keys),
            mark: None,
            count: None,
            on_press: Message::Navigate(page),
        };
        let room = self.host.room.as_ref();
        let mut sala = item(Page::Host, Icon::ShareScreen, t!("app-room"), "Ctrl+3");
        let visiting = self
            .guest
            .as_ref()
            .filter(|_| room.is_none() && !self.probe);
        if let Some(state) = visiting {
            sala.tip = t!(
                "app-target-shortcut",
                destino = guest::room_title(state),
                atajo = "Ctrl+3"
            );
        } else if self.host.is_open() {
            sala.mark = self.sharing_screen().then(|| self.live_mark());
            let guests = room.map_or(0, |room| room.guests.len());
            sala.count = (guests > 0).then(|| guests.to_string());
            sala.tip = match guests {
                0 => t!("app-room-open-without-guests").to_owned(),
                1 => t!("app-room-open-guest").to_owned(),
                n => t!("app-room-open-guests", n = n),
            };
        }
        let top = vec![
            item(Page::Home, Icon::Home, t!("app-home"), "Ctrl+1"),
            item(Page::Friends, Icon::Users, t!("app-friends"), "Ctrl+2"),
            sala,
        ];
        let account_glyph: Element<'_, Message> = match &self.account {
            Some(account) => coroom_ui::avatar::seat_lamp(
                &self.theme,
                &account.display_name,
                avatars::of(self, account.avatar),
                RAIL_AVATAR,
                self.own_lamp(),
                coroom_ui::style::Surface::Sidebar,
            ),
            None => glyph(Page::Account, Icon::UserRound),
        };
        let bottom = vec![
            item(Page::Settings, Icon::Settings, t!("app-settings"), "Ctrl+,"),
            RailItem {
                glyph: container(account_glyph)
                    .id(iced_widget::Id::new(RAIL_ACCOUNT_ID))
                    .into(),
                label: t!("app-account").to_owned(),
                tip: self.account.as_ref().map_or_else(
                    || t!("app-account").to_owned(),
                    |account| t!("app-account-of", name = account.display_name.as_str()),
                ),
                mark: None,
                count: None,
                on_press: Message::Navigate(Page::Account),
            },
        ];
        let header: Element<'_, Message> = if wide {
            row![
                icon_with(Icon::Coroom, BRAND_ICON, SvgClass::Accent),
                ui::heading(crate::ui::runner::TITLE)
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        } else {
            icon_with(Icon::Coroom, BRAND_ICON, SvgClass::Accent)
        };
        let footer = match visiting {
            Some(state) => Some(guest::rail_footer(self, state, wide)),
            None => room.map(|room| self.rail_footer(room, wide)),
        };
        let selected = Page::ALL.iter().position(|page| *page == self.page);
        container(ui::rail(header, top, footer, bottom, selected, wide))
            .id(iced_widget::Id::new(RAIL_ID))
            .height(Length::Fill)
            .into()
    }

    pub(crate) fn live_mark(&self) -> Element<'_, Message> {
        use coroom_ui::style::ContainerClass;
        let dot = coroom_ui::tokens::size::DOT;
        let ring: Element<'_, Message> = match self.live_pulse() {
            Some(t) => {
                let side = dot + (LIVE_MARK - dot) * t;
                container(iced_widget::Space::new())
                    .width(Length::Fixed(side))
                    .height(Length::Fixed(side))
                    .class(ContainerClass::AvatarRing(Tone::Live))
                    .into()
            }
            None => iced_widget::Space::new().into(),
        };
        iced_widget::stack![
            iced_widget::center(ring),
            iced_widget::center(
                container(iced_widget::Space::new())
                    .width(Length::Fixed(dot))
                    .height(Length::Fixed(dot))
                    .class(ContainerClass::Dot(Tone::Live))
            ),
        ]
        .width(Length::Fixed(LIVE_MARK))
        .height(Length::Fixed(LIVE_MARK))
        .into()
    }
}
