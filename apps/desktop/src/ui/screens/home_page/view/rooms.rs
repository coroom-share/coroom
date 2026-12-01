use super::*;

pub(crate) fn own_rooms(app: &App) -> Vec<&OwnRoom> {
    let hosted = room_code(app);
    app.own_rooms
        .iter()
        .filter(|room| Some(room.code.as_str()) != hosted)
        .collect()
}

pub(super) fn own_room_ticket<'a>(app: &'a App, room: &'a OwnRoom) -> Element<'a, Message> {
    let hosting = app.host.is_open() || app.guest.is_some();
    let blocked = server_down(app) || hosting;
    let seat: Element<'a, Message> = match &app.account {
        Some(account) => avatars::view(app, &account.display_name, account.avatar, size::AVATAR),
        None => icon_with(Icon::Monitor, size::AVATAR, SvgClass::Accent),
    };
    let body = ticket_body(
        seat,
        t!("home-own-room-title", device = room.device.as_str()),
        with_reason(
            ui::secondary(t!("home-own-room-detail"))
                .wrapping(Wrapping::WordOrGlyph)
                .into(),
            app,
        ),
        &room.code,
    );
    ui::ticket(body, enter_stub(&room.code, blocked))
}

pub(super) fn request_card<'a>(
    app: &'a App,
    request: &'a coroom_transport::proto::api::FriendRequest,
) -> Element<'a, Message> {
    let busy = app.friends_page.busy;
    container(ui::list_row(
        Some(avatars::view(
            app,
            &request.user.display_name,
            request.user.avatar,
            size::AVATAR,
        )),
        t!(
            "app-name-wants-be-your-friend",
            name = request.user.display_name
        ),
        Some(format!("@{}", request.user.username)),
        vec![
            ui::flat(
                t!("home-decline"),
                (!busy).then(|| Message::Friends(FriendsMsg::Decline(request.id))),
            )
            .into(),
            ui::normal(
                t!("home-accept"),
                (!busy).then(|| Message::Friends(FriendsMsg::Accept(request.id))),
            )
            .into(),
        ],
    ))
    .width(Length::Fill)
    .class(ContainerClass::Card)
    .into()
}
