use super::*;
use iced_widget::column;

pub(super) fn online_seat<'a>(app: &App, friend: &Friend) -> Element<'a, Message> {
    let in_room = app
        .host
        .room
        .as_ref()
        .is_some_and(|room| room.guests.iter().any(|guest| guest.user == friend.id));
    let status = if in_room {
        t!("home-in-your-room")
    } else if app.home.asked_at.contains_key(&friend.id) {
        t!("home-asked-status")
    } else {
        activity_text(friend)
    };
    let seat = column![
        coroom_ui::avatar::seat_lamp(
            &app.theme,
            &friend.display_name,
            avatars::of(app, friend.avatar),
            seat::ROW,
            (!server_down(app)).then_some(Tone::Success),
            Surface::Window,
        ),
        column![
            ui::one_line(friend.display_name.clone(), |content| {
                text(content)
                    .size(type_size::CAPTION)
                    .font(coroom_ui::font::UI)
            }),
            ui::caption(status)
                .align_x(iced_core::alignment::Horizontal::Center)
                .wrapping(Wrapping::Word),
        ]
        .align_x(Alignment::Center),
    ]
    .spacing(space::XXS)
    .width(Length::Fixed(seat::LABEL))
    .align_x(Alignment::Center);
    let seat = ui::with_tooltip(
        coroom_ui::animate::button(seat)
            .padding(space::XXS)
            .class(ButtonClass::Flat)
            .press_scale(true)
            .on_press(Message::Navigate(Page::Friends)),
        t!(
            "home-online-face",
            name = friend.display_name,
            status = status
        ),
    );
    let invite = (app.host.is_open() && !in_room).then(|| {
        coroom_ui::animate::button(
            text(t!("home-invite"))
                .size(type_size::CAPTION)
                .font(SEMIBOLD),
        )
        .padding(Padding::from([space::XXS, space::S]))
        .class(ButtonClass::Normal)
        .on_press_maybe(room_code(app).map(|_| on(Msg::Invite(friend.id))))
        .into()
    });
    column![seat, ui::slot(invite)]
        .spacing(2)
        .align_x(Alignment::Center)
        .into()
}

pub(super) fn online_now(app: &App) -> Element<'_, Message> {
    let online: Vec<&Friend> = app
        .friends
        .loaded()
        .map(|friends| {
            sorted_friends(friends)
                .into_iter()
                .filter(|friend| friend.online)
                .collect()
        })
        .unwrap_or_default();
    let summary = match online.len() {
        0 => t!("home-online-now-none").to_owned(),
        1 => t!("home-online-now-one").to_owned(),
        n => t!("home-online-now-many", count = n),
    };
    let summary = match friends::last_known(app).filter(|_| server_down(app)) {
        Some(updated) => format!("{summary} · {updated}"),
        None => summary,
    };
    let header = row![
        ui::heading(t!("home-online-now")),
        ui::secondary(summary).wrapping(Wrapping::None),
        ui::fill(),
        ui::button_with(
            Kind::Link,
            t!("home-see-friends"),
            Some(Icon::Users),
            Some(Message::Navigate(Page::Friends))
        ),
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center);
    let body: Element<'_, Message> = match &app.friends {
        Load::Idle | Load::Loading => ui::secondary(t!("home-loading")).into(),
        Load::Failed(err) => row![
            ui::secondary(t!("home-load-failed-detail", err = err)).wrapping(Wrapping::WordOrGlyph),
            ui::button_with(
                Kind::Link,
                t!("home-retry"),
                Some(Icon::Refresh),
                Some(Message::Friends(FriendsMsg::Reload))
            )
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .into(),
        Load::Loaded(friends) if friends.friends.is_empty() => row![
            column![
                ui::strong(t!("home-empty-title")),
                ui::secondary(t!("home-empty-text")).wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(2)
            .width(Length::Fill),
            ui::button_with(
                Kind::Normal,
                t!("home-add-friend"),
                Some(Icon::UserPlus),
                Some(on(Msg::AddFriend))
            )
        ]
        .spacing(space::M)
        .align_y(Alignment::Center)
        .into(),
        Load::Loaded(_) if online.is_empty() => ui::secondary(t!("home-online-now-empty"))
            .wrapping(Wrapping::WordOrGlyph)
            .into(),
        Load::Loaded(_) => {
            let mut seats = Row::new().spacing(space::XXS).align_y(Alignment::Start);
            for friend in online.iter().take(ONLINE_SHOWN) {
                seats = seats.push(online_seat(app, friend));
            }
            if online.len() > ONLINE_SHOWN {
                seats = seats.push(
                    container(ui::caption(t!(
                        "home-online-more",
                        count = online.len() - ONLINE_SHOWN
                    )))
                    .center_y(Length::Fixed(seat::ROW + 2.0 * space::XXS)),
                );
            }
            seats.wrap().vertical_spacing(space::XS).into()
        }
    };
    column![header, body].spacing(space::S).into()
}
