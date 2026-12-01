use super::*;
use iced_widget::column;

pub(super) fn requests<'a>(app: &'a App, friends: &'a Friends) -> Option<Element<'a, Message>> {
    if friends.incoming.is_empty() && friends.outgoing.is_empty() {
        return None;
    }
    let busy = app.friends_page.busy;
    let incoming = friends.incoming.iter().map(|request| {
        ui::list_row(
            Some(seat(
                app,
                &request.user.display_name,
                request.user.avatar,
                None,
            )),
            request.user.display_name.as_str(),
            Some(t!(
                "home-wants-to-be-friend",
                username = request.user.username
            )),
            vec![
                ui::flat(
                    t!("home-decline"),
                    (!busy).then(|| on(Msg::Decline(request.id))),
                )
                .into(),
                ui::primary(
                    t!("home-accept"),
                    (!busy).then(|| on(Msg::Accept(request.id))),
                )
                .into(),
            ],
        )
    });
    let outgoing = friends.outgoing.iter().map(|request| {
        ui::list_row(
            Some(seat(
                app,
                &request.user.display_name,
                request.user.avatar,
                None,
            )),
            request.user.display_name.as_str(),
            Some(t!("home-pending", username = request.user.username)),
            vec![
                ui::flat(
                    t!("home-withdraw"),
                    (!busy).then(|| on(Msg::Decline(request.id))),
                )
                .into(),
            ],
        )
    });
    Some(
        column![
            group_title(
                t!("home-requests"),
                friends.incoming.len() + friends.outgoing.len()
            ),
            ui::boxed_list(incoming.chain(outgoing).collect())
        ]
        .spacing(space::XS)
        .into(),
    )
}

pub(super) fn action_samples<'a>() -> Vec<Element<'a, Message>> {
    vec![
        ui::button_with(Kind::Normal, t!("home-invite"), None, None).into(),
        ui::button_with(
            Kind::Primary,
            t!("home-ask-to-join"),
            Some(Icon::LogIn),
            None,
        )
        .into(),
        ui::button_with(Kind::Normal, t!("home-asked"), Some(Icon::LogIn), None).into(),
    ]
}

pub(super) fn friend_row<'a>(app: &'a App, friend: &'a Friend) -> Element<'a, Message> {
    let invite_button = |on_press: Option<Message>| {
        ui::button_with(Kind::Normal, t!("home-invite"), None, on_press)
    };
    let hosting = friend.online && friend.activity == Activity::Hosting;
    let invite: Option<Element<'_, Message>> = if !friend.online {
        None
    } else if hosting && home::can_ask(app) {
        Some(if app.home.asked_at.contains_key(&friend.id) {
            ui::with_tooltip(
                ui::button_with(Kind::Normal, t!("home-asked"), Some(Icon::LogIn), None),
                t!("home-asked-tip", name = friend.display_name),
            )
        } else {
            ui::button_with(
                Kind::Primary,
                t!("home-ask-to-join"),
                Some(Icon::LogIn),
                (!home::server_down(app)).then(|| on_home(HomeMsg::AskToJoin(friend.id))),
            )
            .into()
        })
    } else if !app.host.is_open() {
        Some(ui::with_tooltip(
            invite_button(Some(on_home(HomeMsg::Invite(friend.id)))),
            t!("home-invite-not-room-tip"),
        ))
    } else if home::room_code(app).is_none() {
        Some(ui::with_tooltip(
            invite_button(None),
            t!("home-invite-opening-tip"),
        ))
    } else {
        Some(invite_button(Some(on_home(HomeMsg::Invite(friend.id)))).into())
    };
    let lamp = if friend.online && !home::server_down(app) {
        Tone::Success
    } else {
        Tone::Neutral
    };
    ui::list_row(
        Some(seat(app, &friend.display_name, friend.avatar, Some(lamp))),
        friend.display_name.as_str(),
        Some(format!("@{}", friend.username)),
        vec![
            ui::reserve(action_samples(), invite)
                .align_x(iced_core::alignment::Horizontal::Right)
                .into(),
            ui::icon_button(
                Icon::Trash,
                t!("home-remove-friend"),
                Some(on(Msg::Remove {
                    user: friend.id,
                    name: friend.display_name.clone(),
                })),
            ),
        ],
    )
}
