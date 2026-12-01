use super::*;
use iced_widget::column;

pub(super) fn share_block(app: &App, real: bool, height: Length) -> Element<'_, Message> {
    let open = app.host.is_open();
    let content: Element<'_, Message> = match &app.guest {
        Some(state) if !open => {
            let title = match &state.host_name {
                Some(name) => t!("home-visiting", name = name),
                None => t!("home-visiting-unknown").to_owned(),
            };
            column![
                block_header(title, t!("home-visiting-text")),
                block_filler(height),
                spaced(
                    row![
                        ui::fill(),
                        ui::button_with(
                            Kind::Primary,
                            t!("home-back-to-room"),
                            Some(Icon::ArrowLeft),
                            real.then_some(Message::Navigate(Page::Host))
                        )
                    ],
                    space::M
                ),
            ]
            .into()
        }
        _ => {
            let blocked = server_down(app) && !open;
            let mut header =
                Row::new()
                    .spacing(space::S)
                    .align_y(Alignment::Start)
                    .push(block_header(
                        t!("home-share-title"),
                        if open {
                            t!("home-share-open-text")
                        } else {
                            t!("home-share-text")
                        },
                    ));
            if let Some(label) = app
                .sharing_screen()
                .then(|| crate::ui::screens::host::live_pill(app))
                .flatten()
            {
                header = header.push(label);
            }
            let (tone, text) = room_state(app);
            let state: Element<'_, Message> = if blocked {
                reason(t!("home-offline-reason"))
            } else if !open && app.readiness.pending(checks::Side::Host) {
                readiness::pending_line(checks::Side::Host)
            } else {
                row![
                    ui::dot(tone),
                    ui::secondary(text).wrapping(Wrapping::WordOrGlyph)
                ]
                .spacing(space::XS)
                .align_y(Alignment::Center)
                .into()
            };
            let foot = row![
                container(state).width(Length::Fill),
                ui::button_with(
                    Kind::Primary,
                    if open {
                        t!("home-see-room")
                    } else {
                        t!("home-share")
                    },
                    Some(Icon::ShareScreen),
                    (real && !blocked).then(|| on(Msg::Share))
                )
            ]
            .spacing(space::M)
            .align_y(Alignment::Center);
            column![
                header,
                spaced(room_seats(app), space::S),
                block_filler(height),
                spaced(foot, space::S),
            ]
            .into()
        }
    };
    container(content)
        .padding(BLOCK_PADDING)
        .width(Length::Fill)
        .height(height)
        .class(ContainerClass::CardLive {
            live: if app.sharing_screen() { 1.0 } else { 0.0 },
            glow: 0.0,
        })
        .into()
}

pub(crate) fn room_state(app: &App) -> (Tone, String) {
    match &app.host.room {
        Some(room) if room.code.is_some() => (
            Tone::Success,
            match room.guests.len() {
                0 => t!("home-room-open-empty").to_owned(),
                1 => t!("home-room-open-one").to_owned(),
                count => t!("home-room-open-many", count = count),
            },
        ),
        _ if app.host.is_open() => (Tone::Warning, t!("home-room-opening").to_owned()),
        _ => (Tone::Neutral, t!("home-room-closed").to_owned()),
    }
}

pub(super) fn room_seats(app: &App) -> Element<'_, Message> {
    use coroom_transport::Path;
    use coroom_ui::avatar::{RING_PADDING, ringed_lamp};
    let room = app.host.room.as_ref();
    let talking = |guest: u32| room.is_some_and(|room| room.voice.talkers.contains(&guest));
    let slot = seat::LABEL.max(ROOM_SEAT + 2.0 * RING_PADDING);
    let place = |seat: Element<'static, Message>, label: Option<String>| {
        let mut column = Column::new()
            .spacing(space::XXS)
            .width(Length::Fixed(slot))
            .align_x(Alignment::Center)
            .push(seat);
        if let Some(label) = label {
            column = column.push(ui::one_line(label, |content| {
                text(content)
                    .size(type_size::CAPTION)
                    .font(coroom_ui::font::UI)
                    .class(TextClass::Secondary)
            }));
        }
        Element::from(column)
    };
    let mut seats: Vec<Element<'_, Message>> = Vec::new();
    if let Some(account) = &app.account {
        seats.push(place(
            ringed_lamp(
                &app.theme,
                &account.display_name,
                avatars::of(app, account.avatar),
                ROOM_SEAT,
                talking(0),
                None,
                Surface::Card,
            ),
            Some(t!("home-you").to_owned()),
        ));
    }
    let guests = room.map(|room| room.guests.as_slice()).unwrap_or_default();
    for guest in guests.iter().take(ROOM_SEATS - 1) {
        seats.push(place(
            ringed_lamp(
                &app.theme,
                &guest.name,
                avatars::of(app, guest.avatar),
                ROOM_SEAT,
                talking(guest.guest.0),
                Some(match guest.path {
                    Some(Path::Direct) => Tone::Success,
                    Some(Path::Relayed) | None => Tone::Warning,
                }),
                Surface::Card,
            ),
            Some(guest.name.clone()),
        ));
    }
    let taken = seats.len();
    for number in taken + 1..=seat::ROW_MIN {
        seats.push(place(
            container(ui::empty_seat(number, ROOM_SEAT))
                .padding(RING_PADDING)
                .into(),
            None,
        ));
    }
    if guests.len() > ROOM_SEATS - 1 {
        seats.push(
            container(ui::secondary(t!(
                "home-online-more",
                count = guests.len() - (ROOM_SEATS - 1)
            )))
            .center_y(Length::Fixed(ROOM_SEAT + 2.0 * RING_PADDING))
            .into(),
        );
    }
    Row::with_children(seats)
        .spacing(space::XS)
        .align_y(Alignment::Start)
        .wrap()
        .vertical_spacing(space::XS)
        .into()
}
