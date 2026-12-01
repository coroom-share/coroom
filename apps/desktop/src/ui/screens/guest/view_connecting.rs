use super::*;
use iced_widget::column;

pub(super) fn connecting<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let [signal, keys, link, quality, video] = marks(state);
    let steps = ui::boxed_list(vec![
        step(
            signal,
            t!("room-signaling"),
            state
                .host_name
                .as_ref()
                .map(|name| t!("room-inside-room-name", name = name)),
            None,
        ),
        step(
            keys,
            t!("room-keys-room"),
            Some(t!("room-encrypted-end-a-end-with").to_owned()),
            None,
        ),
        step(
            link,
            t!("room-connection-with-host"),
            state.path.map(|path| {
                let text = match path {
                    Path::Direct => t!("room-direct-between-two-computers"),
                    Path::Relayed => t!("room-by-relay-server"),
                };
                match state.remote {
                    Some(remote) => format!("{text} · {remote}"),
                    None => text.to_owned(),
                }
            }),
            state.trying_paths().then(|| spinner(app, state)),
        ),
        step(
            quality,
            t!("room-quality-connection"),
            state
                .estimate
                .map(|e| format!("{} · {}", stats::ms(e.rtt_ms), e.level.label())),
            None,
        ),
        step(video, t!("room-video"), state.codec.clone(), None),
    ]);
    let mut heading = row![ui::title(t!("room-joining-in-room"))]
        .spacing(space::S)
        .align_y(Alignment::Center);
    if !state.code.trim().is_empty() {
        heading = heading.push(ui::code_cells(&state.code, CodeSize::Small));
    }
    let people = room_seats(app, state, false);
    let chat_width = if state.panel == Some(Tab::Chat) {
        size::STATS_PANEL
    } else {
        0.0
    };
    let room = (app.window.width - video_left(app) - chat_width - 2.0 * space::L)
        .clamp(seat::LABEL, WAITING_WIDTH);
    let others = (!people.is_empty()).then(|| {
        container(seat_row(
            &app.theme,
            &people,
            named_seats(coroom_ui::style::Surface::Window),
        ))
        .width(Length::Fixed(named_row_width(
            people.len(),
            room - seat::LABEL - space::XS,
        )))
        .into()
    });
    let mut seats = iced_widget::Row::new()
        .spacing(space::XS)
        .align_y(Alignment::Start);
    if let Some(others) = others {
        let others: Element<'a, Message> = others;
        seats = seats.push(others);
    }
    let seats = seats.push(own_place(app, state));
    let header = column![heading.wrap(), seats]
        .spacing(space::M)
        .width(Length::Fill)
        .align_x(Alignment::Center);
    let above = |gap: f32, content: Element<'a, Message>| -> Element<'a, Message> {
        container(content)
            .padding(Padding {
                top: gap,
                ..Padding::ZERO
            })
            .into()
    };
    let mut actions = row![ui::flat(t!("room-cancel"), Some(on(Msg::Cancel)))].spacing(space::XS);
    if state.feed.has_frame() {
        actions = actions
            .push(ui::fill())
            .push(ui::primary(t!("room-see-already"), Some(on(Msg::Continue))));
    }
    let cards = Column::new()
        .max_width(WAITING_WIDTH)
        .push(header)
        .push(above(space::M, steps))
        .push(ui::slot(state.reconnecting.as_ref().map(|_| {
            above(
                space::M,
                ui::banner::<Message>(Tone::Warning, t!("notice-connection-lost"), None),
            )
        })))
        .push(ui::slot(
            state
                .estimate
                .as_ref()
                .map(|estimate| above(space::M, quality_card(estimate))),
        ))
        .push(above(space::M, actions.into()));
    let body: Element<'a, Message> =
        scrollable(container(cards).padding(space::L).center_x(Length::Fill))
            .height(Length::Fill)
            .width(Length::Fill)
            .into();
    let panel = (state.panel == Some(Tab::Chat)).then(|| {
        container(chat::panel(app, Surface::Window))
            .width(Length::Fixed(size::STATS_PANEL))
            .height(Length::Fill)
            .padding(Padding {
                top: space::S,
                right: space::S,
                bottom: space::S,
                left: 0.0,
            })
            .into()
    });
    let main = row![body, ui::slot(panel)].height(Length::Fill);
    let page = column![waiting_header(app, state), main].height(Length::Fill);
    let bubbles = chat::bubbles(app).map(|bubbles| {
        container(bubbles)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Right)
            .align_y(Vertical::Bottom)
            .padding(space::S)
            .into()
    });
    stack![page, ui::slot(bubbles)].into()
}
