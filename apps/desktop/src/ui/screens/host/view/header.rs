use super::*;
use iced_widget::{column, row};

pub fn spaced(code: &str) -> String {
    let (a, b) = code.split_at(code.len().min(3));
    if b.is_empty() {
        a.to_owned()
    } else {
        format!("{a} {b}")
    }
}

pub(super) fn route_summary(room: &Room) -> Option<&'static str> {
    use coroom_transport::Path;
    let direct = room.guests.iter().any(|g| g.path == Some(Path::Direct));
    let relayed = room.guests.iter().any(|g| g.path == Some(Path::Relayed));
    match (direct, relayed) {
        (true, true) => Some(t!("host-path-mixed")),
        (true, false) => Some(t!("host-path-direct")),
        (false, true) => Some(t!("host-path-relay")),
        (false, false) => None,
    }
}

pub(super) fn voice_only(state: &State) -> bool {
    state.switching.is_none()
        && state
            .shared
            .as_ref()
            .is_some_and(|shared| shared.mode == ShareMode::Nothing)
}

pub(super) fn room_facts(room: &Room) -> String {
    let mut facts = vec![match room.guests.len() {
        0 => t!("host-without-guests").to_owned(),
        1 => t!("host-a-guest").to_owned(),
        n => t!("host-n-guests", n = n),
    }];
    if let Some(route) = route_summary(room) {
        facts.push(route.to_owned());
    }
    facts.join(" · ")
}

pub(super) fn link_lamp(status: &GuestStatus) -> Tone {
    match status.path {
        Some(coroom_transport::Path::Direct) => Tone::Success,
        Some(coroom_transport::Path::Relayed) | None => Tone::Warning,
    }
}

pub(super) fn own_name(app: &App) -> String {
    app.account
        .as_ref()
        .map_or_else(|| t!("host-your").to_owned(), |a| a.display_name.clone())
}

pub(super) const SEAT_SLOT: f32 = seat::LABEL + space::XS;

pub(super) fn seats_that_fit(width: f32) -> usize {
    (((width + space::XS) / SEAT_SLOT).floor() as usize).max(seat::ROW_MIN)
}

pub(super) fn room_seats<'a>(app: &App, room: &Room, width: f32) -> Element<'a, Message> {
    let name = own_name(app);
    let own = app.account.as_ref().and_then(|account| account.avatar);
    let mut people = vec![
        Seated::new(&name)
            .picture(avatars::of(app, own))
            .talking(room.voice.talkers.contains(&0)),
    ];
    people.extend(room.guests.iter().map(|status| {
        Seated::new(&status.name)
            .picture(avatars::of(app, status.avatar))
            .lamp(Some(link_lamp(status)))
            .talking(room.voice.talkers.contains(&status.guest.0))
    }));
    let row = seat_row(
        &app.theme,
        &people,
        SeatRow::default()
            .max(seats_that_fit(width))
            .names(SeatNames::Below)
            .on(Surface::Window),
    );
    let inset = (seat::LABEL - seat::ROW) / 2.0;
    Shift::new(row, Vector::new(-inset.max(0.0), 0.0)).into()
}

pub(super) fn room_header<'a>(app: &'a App, room: &'a Room) -> Element<'a, Message> {
    let title = app.account.as_ref().map_or_else(
        || t!("host-your-room").to_owned(),
        |account| t!("host-room", name = account.display_name.as_str()),
    );
    let facts = ui::one_line(room_facts(room), ui::secondary).width(Length::Fill);
    let diagnostics = Message::Diagnostics(crate::ui::screens::diagnostics::Msg::Open);
    let close = ui::button_with(
        Kind::Destructive,
        t!("host-close-room"),
        Some(Icon::Close),
        (!app.host.stopping).then(|| on(Msg::Stop)),
    );
    let width = content_width(app);
    if compact(app) {
        let head = row![
            ui::one_line(title, ui::title).width(Length::Fill),
            ui::icon_button(Icon::Stethoscope, t!("app-diagnostics"), Some(diagnostics)),
            close,
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center);
        let status = row![room_badge(app, room, false), facts]
            .spacing(space::XS)
            .align_y(Alignment::Center);
        return column![
            head,
            column![room_seats(app, room, width), status].spacing(space::XS),
            code_ticket(app, room),
        ]
        .spacing(space::S)
        .into();
    }
    let title = row![ui::one_line(title, ui::title), room_badge(app, room, true),]
        .spacing(space::S)
        .align_y(Alignment::Center);
    let actions = row![
        ui::button_with(
            Kind::Normal,
            t!("app-diagnostics"),
            Some(Icon::Stethoscope),
            Some(diagnostics),
        ),
        close,
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center);
    let people = column![
        room_seats(app, room, width - TICKET_WIDTH - space::M),
        facts
    ]
    .spacing(space::XS)
    .width(Length::Fill);
    let ticket = container(code_ticket(app, room)).width(Length::Fixed(TICKET_WIDTH));
    column![
        row![container(title).width(Length::Fill), actions]
            .spacing(space::M)
            .align_y(Alignment::Center),
        row![people, ticket]
            .spacing(space::M)
            .align_y(Alignment::Center),
    ]
    .spacing(space::S)
    .into()
}
