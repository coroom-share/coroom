use super::*;
use iced_widget::column;

pub(super) fn stage<'a>(
    app: &'a App,
    state: &'a State,
    title: &'a str,
    detail: String,
    action: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let people = room_seats(app, state, true);
    let beside_panel = if state.panel.is_some() && !state.immersive {
        size::STATS_PANEL + space::S
    } else {
        0.0
    };
    let room =
        (app.window.width - video_left(app) - 2.0 * space::S - beside_panel - 2.0 * space::L)
            .clamp(seat::LABEL, STAGE_WIDTH);
    let row_width = named_row_width(people.len(), room);
    let seats = container(seat_row(
        &app.theme,
        &people,
        named_seats(coroom_ui::style::Surface::Overlay),
    ))
    .width(Length::Fixed(row_width));
    let talking: Vec<&str> = people
        .iter()
        .filter(|person| person.talking)
        .map(|person| person.name)
        .collect();
    let talking = (!talking.is_empty()).then(|| {
        Element::from(ui::one_line(
            t!("room-speaking", names = talking.join(", ")),
            |content| overlay_text(content).size(type_size::CAPTION),
        ))
    });
    let mut content = column![
        seats,
        container(ui::slot(talking))
            .height(Length::Fixed(TALKING_LINE))
            .center_x(Length::Fill),
        container(
            text(title)
                .size(type_size::TITLE)
                .font(coroom_ui::font::SEMIBOLD)
                .class(TextClass::Overlay)
                .align_x(Horizontal::Center)
                .wrapping(Wrapping::WordOrGlyph)
        )
        .padding(Padding {
            top: space::S,
            ..Padding::ZERO
        }),
        overlay_text(detail)
            .size(type_size::BODY)
            .wrapping(Wrapping::WordOrGlyph)
            .align_x(Horizontal::Center),
    ]
    .spacing(space::XS)
    .align_x(Alignment::Center)
    .max_width(room);
    if let Some(action) = action {
        content = content.push(container(action).padding(Padding {
            top: space::S,
            ..Padding::ZERO
        }));
    }
    container(
        container(center(content).padding(Padding {
            right: space::L + beside_panel,
            ..Padding::new(space::L)
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .class(ContainerClass::Overlay),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding {
        top: BELOW_BAR,
        right: space::S,
        bottom: space::S,
        left: space::S,
    })
    .into()
}

pub(super) fn nothing_shared_view<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let host = state
        .host_name
        .as_deref()
        .map_or_else(|| t!("room-the-host").to_owned(), str::to_owned);
    stage(
        app,
        state,
        t!("room-nobody-is-sharing"),
        t!("room-nobody-is-sharing-detail", host = host.as_str()),
        None,
    )
}

pub(super) fn video_off_view<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let detail = match state.host_name.as_deref() {
        Some(host) => t!("room-you-turned-off-video-detail", host = host),
        None => t!("room-you-turned-off-video-detail-without-name").to_owned(),
    };
    let key = app.settings.input.shortcuts.video;
    let keys = container(
        text(format!("Ctrl+Alt+{key}"))
            .size(type_size::CAPTION)
            .font(coroom_ui::font::SEMIBOLD)
            .class(TextClass::Overlay),
    )
    .padding(Padding::from([2.0, 8.0]))
    .class(ContainerClass::OverlaySegmented);
    let action = row![
        ui::button_with(
            Kind::Primary,
            t!("room-turn-on-video"),
            Some(Icon::Monitor),
            Some(on(Msg::ToggleVideo)),
        ),
        keys,
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    stage(
        app,
        state,
        t!("room-you-turned-off-video"),
        detail,
        Some(action.into()),
    )
}
