use super::*;
use iced_widget::{column, row};

pub(super) fn request_tray<'a>(app: &'a App, room: &'a Room) -> Element<'a, Message> {
    let mut list = iced_widget::keyed::Column::new();
    for request in &app.host.join_requests {
        list = list.push(
            TrayKey::Request(request.user),
            tray_entry(
                app,
                join_request_card(app, room, request, false),
                app.host.motion.request_entered(app, request.at),
                0.0,
            ),
        );
    }
    for leaving in &app.host.motion.requests_leaving {
        list = list.push(
            TrayKey::Leaving(leaving.request.user, leaving.since),
            tray_entry(
                app,
                join_request_card(app, room, &leaving.request, true),
                1.0,
                exit_progress(app, leaving.since),
            ),
        );
    }
    list.into()
}

pub(super) fn tray_entry<'a>(
    app: &App,
    content: Element<'a, Message>,
    entered: f32,
    left: f32,
) -> Element<'a, Message> {
    let fall = app.motion().slide(space::M) * (1.0 - entered);
    Collapse::new(
        Shift::new(
            container(content).padding(Padding {
                top: space::M,
                ..Padding::ZERO
            }),
            Vector::new(0.0, -fall),
        ),
        entered * (1.0 - left),
    )
    .into()
}

pub(super) fn join_request_card<'a>(
    app: &'a App,
    room: &'a Room,
    request: &'a JoinRequest,
    leaving: bool,
) -> Element<'a, Message> {
    let ago = app
        .now
        .saturating_duration_since(request.at)
        .min(JOIN_REQUEST_TTL);
    let remaining = JOIN_REQUEST_TTL.saturating_sub(ago);
    let left = remaining.as_secs().max(u64::from(!leaving));
    let fraction = remaining.as_secs_f32() / JOIN_REQUEST_TTL.as_secs_f32();
    let decline = ui::flat(
        t!("host-not-now"),
        (!leaving).then(|| on(Msg::DeclineJoin(request.user))),
    );
    let allow = ui::button_with(
        request_kind(&app.host),
        t!("host-stop-join"),
        Some(Icon::LogIn),
        room.code
            .as_ref()
            .filter(|_| !leaving)
            .map(|_| on(Msg::AllowJoin(request.user))),
    );
    let stub: Element<'a, Message> = if compact(app) {
        column![allow, decline]
            .spacing(space::XXS)
            .align_x(Alignment::Center)
            .into()
    } else {
        row![decline, allow]
            .spacing(space::XS)
            .align_y(Alignment::Center)
            .into()
    };
    let body = column![
        row![
            avatars::view(
                app,
                &request.name,
                avatars::of_user(app, request.user),
                size::AVATAR,
            ),
            column![
                ui::one_line(t!("host-name-asks-join", name = request.name), ui::strong)
                    .width(Length::Fill),
                row![
                    ui::secondary(t!("host-expires-in")).wrapping(Wrapping::None),
                    ui::figure(ui::secondary, stats::clock(left), &[stats::CLOCK_WIDEST]),
                ]
                .spacing(space::XXS)
            ]
            .spacing(2)
            .width(Length::Fill),
        ]
        .spacing(space::S)
        .align_y(Alignment::Center),
        progress_bar(0.0..=1.0, fraction)
            .girth(Length::Fixed(TIME_BAR))
            .class(ProgressClass::Accent),
    ]
    .spacing(space::XS);
    ui::ticket_accent(body, stub)
}

pub(in crate::ui::screens::host) fn request_kind(state: &State) -> Kind {
    match state.changing_source || voice_only(state) {
        true => Kind::Normal,
        false => Kind::Primary,
    }
}
