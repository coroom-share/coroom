use super::*;
use iced_widget::column;

pub(super) fn tray<'a>(app: &'a App) -> Element<'a, Message> {
    let mut invitations: Vec<&Invitation> = app.invitations.iter().collect();
    invitations.sort_by_key(|invitation| std::cmp::Reverse(received_at(app, invitation)));
    let invitations: Vec<&Invitation> = invitations.into_iter().take(INVITATIONS_SHOWN).collect();
    let requests = app
        .friends
        .loaded()
        .map(|friends| friends.incoming.as_slice())
        .unwrap_or_default();
    let own = own_rooms(app);
    let count = own.len() + invitations.len() + requests.len();
    let summary = match count {
        0 => t!("home-tray-empty").to_owned(),
        _ => t!("home-tray-detail").to_owned(),
    };
    let header = row![
        ui::heading(t!("home-tray")),
        ui::slot((count > 0).then(|| ui::rail_count(count.to_string()))),
        ui::secondary(summary).wrapping(Wrapping::None),
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center);
    let mut entries: Vec<Element<'a, Message>> = Vec::new();
    for room in own {
        entries.push(tray_entry(app, own_room_ticket(app, room), 1.0, 0.0));
    }
    for invitation in invitations {
        let since = received_at(app, invitation);
        entries.push(tray_entry(
            app,
            invitation_ticket(app, invitation, since, false),
            entered(app, since),
            0.0,
        ));
    }
    for leaving in &app.home.leaving {
        entries.push(tray_entry(
            app,
            invitation_ticket(app, &leaving.invitation, leaving.received, true),
            1.0,
            left(app, leaving.since),
        ));
    }
    for request in requests {
        let since = app
            .home
            .requests_seen
            .get(&request.id)
            .copied()
            .unwrap_or(app.now);
        entries.push(tray_entry(
            app,
            request_card(app, request),
            entered(app, since),
            0.0,
        ));
    }
    column![
        header,
        container(Column::with_children(entries)).padding(Padding {
            top: space::S,
            ..Padding::ZERO
        })
    ]
    .into()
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
                bottom: space::XS,
                ..Padding::ZERO
            }),
            iced_core::Vector::new(0.0, -fall),
        ),
        entered * (1.0 - left),
    )
    .into()
}

pub(super) fn enter_stub<'a>(code: &str, blocked: bool) -> Element<'a, Message> {
    ui::button_with(
        Kind::Normal,
        t!("home-enter"),
        Some(Icon::LogIn),
        (!blocked).then(|| on(Msg::Accept(code.to_owned()))),
    )
    .into()
}

pub(crate) fn busy_reason(app: &App) -> Option<&'static str> {
    if app.host.is_open() {
        Some(t!("home-hosting-reason"))
    } else if app.guest.is_some() {
        Some(t!("home-visiting-reason"))
    } else {
        None
    }
}

pub(super) fn with_reason<'a>(detail: Element<'a, Message>, app: &App) -> Element<'a, Message> {
    match busy_reason(app) {
        Some(why) => iced_widget::column![detail, reason(why)]
            .spacing(space::XXS)
            .into(),
        None => detail,
    }
}

pub(super) fn ticket_body<'a>(
    seat: Element<'a, Message>,
    title: String,
    detail: Element<'a, Message>,
    code: &str,
) -> Row<'a, Message, coroom_ui::Theme, coroom_ui::Renderer> {
    row![
        seat,
        column![ui::strong(title).wrapping(Wrapping::WordOrGlyph), detail]
            .spacing(2)
            .width(Length::Fill),
        ui::code_cells(code, CodeSize::Small),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center)
}

pub(super) fn invitation_ticket<'a>(
    app: &'a App,
    invitation: &'a Invitation,
    received: Instant,
    leaving: bool,
) -> Element<'a, Message> {
    let ago = app
        .now
        .saturating_duration_since(received)
        .min(INVITATION_TTL);
    let remaining = INVITATION_TTL.saturating_sub(ago);
    let left = remaining.as_secs().max(u64::from(!leaving));
    let hosting = app.host.is_open() || app.guest.is_some();
    let blocked = server_down(app) || hosting || leaving;
    let countdown = row![
        ui::secondary(t!("home-invite-expires")).wrapping(Wrapping::None),
        ui::figure(ui::secondary, stats::clock(left), &[stats::CLOCK_WIDEST]),
    ]
    .spacing(space::XXS);
    let body = ticket_body(
        avatars::view(
            app,
            &invitation.from_name,
            avatars::of_user(app, invitation.from_user),
            size::AVATAR,
        ),
        t!("home-invite-title", name = invitation.from_name),
        with_reason(countdown.into(), app),
        &invitation.code,
    )
    .push(ui::flat(
        t!("home-ignore"),
        (!leaving).then(|| on(Msg::Ignore(invitation.from_user))),
    ));
    ui::ticket(body, enter_stub(&invitation.code, blocked))
}
