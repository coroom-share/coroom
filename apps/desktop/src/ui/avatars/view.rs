use super::*;

pub fn of(app: &App, version: Option<u64>) -> Option<&AvatarImage> {
    app.avatars.get(version)
}

pub fn of_user(app: &App, user: u64) -> Option<u64> {
    let friends = app.friends.loaded()?;
    let requests = friends.incoming.iter().chain(&friends.outgoing);
    friends
        .friends
        .iter()
        .chain(requests.map(|request| &request.user))
        .find(|friend| friend.id == user)
        .and_then(|friend| friend.avatar)
}

pub fn of_member(app: &App, guest: u32, own: bool) -> Option<u64> {
    if own {
        return app.account.as_ref()?.avatar;
    }
    if let Some(state) = &app.guest {
        return state
            .members
            .iter()
            .find(|member| member.guest == guest)?
            .avatar;
    }
    app.host
        .room
        .as_ref()?
        .guests
        .iter()
        .find(|status| status.guest.0 == guest)?
        .avatar
}

pub fn view<'a, M: 'a>(app: &App, name: &str, version: Option<u64>, side: f32) -> Element<'a, M> {
    avatar_with(&app.theme, name, of(app, version), side)
}

pub fn ringed_view<'a, M: 'a>(
    app: &App,
    name: &str,
    version: Option<u64>,
    side: f32,
    talking: bool,
) -> Element<'a, M> {
    coroom_ui::avatar::ringed(&app.theme, name, of(app, version), side, talking)
}

pub fn settings_row(app: &App) -> Option<Element<'_, Message>> {
    let account = app.account.as_ref()?;
    let store = &app.avatars;
    let subtitle = if store.busy {
        t!("avatar-saving").to_owned()
    } else {
        t!("avatar-help").to_owned()
    };
    let mut actions = Row::new()
        .spacing(coroom_ui::tokens::space::S)
        .align_y(Alignment::Center);
    if account.avatar.is_some() {
        actions = actions.push(ui::button_with(
            Kind::DestructiveSoft,
            t!("avatar-remove"),
            Some(Icon::Trash),
            (!store.busy).then_some(Message::Avatar(Msg::Remove)),
        ));
    }
    actions = actions.push(ui::button_with(
        Kind::Normal,
        if account.avatar.is_some() {
            t!("avatar-change")
        } else {
            t!("avatar-choose")
        },
        Some(Icon::Image),
        (!store.busy).then_some(Message::Avatar(Msg::Pick)),
    ));
    let mut row = ui::list_row(
        Some(icon_with(Icon::Image, ICON_SIDE, SvgClass::Secondary)),
        t!("avatar-title"),
        Some(subtitle),
        vec![actions.into()],
    );
    if let Some(error) = &store.error {
        row = iced_widget::column![
            row,
            iced_widget::container(
                ui::secondary(error.clone())
                    .class(TextClass::Tone(Tone::Error))
                    .wrapping(Wrapping::WordOrGlyph)
            )
            .padding(iced_core::Padding {
                top: 0.0,
                right: 16.0,
                bottom: 10.0,
                left: 16.0 + ICON_SIDE + coroom_ui::tokens::space::S,
            })
        ]
        .into();
    }
    Some(row)
}
