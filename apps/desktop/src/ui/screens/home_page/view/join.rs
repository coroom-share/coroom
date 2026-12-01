use super::*;
use iced_widget::column;

pub(super) fn code_input(app: &App, real: bool, enabled: bool) -> Element<'_, Message> {
    let typed = !app.home.code.is_empty();
    let shown = joining::grouped(&app.home.code);
    let (size, font) = if typed {
        (CODE_INPUT_TEXT, SEMIBOLD)
    } else {
        (type_size::BODY, coroom_ui::font::UI)
    };
    let mut input = text_input(t!("home-code-placeholder"), &shown)
        .padding(Padding::from([(CODE_INPUT_HEIGHT - 28.0) / 2.0, 14.0]))
        .size(size)
        .line_height(LineHeight::Absolute(ui::px(28.0)))
        .font(font)
        .class(
            if app.home.code_error.is_some() || app.home.join_failure.is_some() {
                InputClass::Invalid
            } else {
                InputClass::Normal
            },
        );
    if real {
        input = input.id(CODE_INPUT_ID);
        if enabled {
            input = input
                .on_input(|value| on(Msg::Code(value)))
                .on_submit(on(Msg::Join));
        }
    }
    container(input).max_width(CODE_INPUT_MAX).into()
}

pub(crate) fn join_reason(app: &App) -> Option<String> {
    Some(if app.host.is_open() {
        t!("home-hosting-reason").to_owned()
    } else if app.guest.is_some() {
        t!("home-visiting-reason").to_owned()
    } else if !is_valid_room_code(&app.home.code) && app.home.code_error.is_none() {
        t!("home-code-reason", length = ROOM_CODE_LEN)
    } else {
        return None;
    })
}

pub(crate) fn join_advisory(app: &App) -> bool {
    app.home.code_error.is_none()
        && app.home.join_failure.is_none()
        && app.readiness.pending(checks::Side::Guest)
}

pub(super) fn join_ticket(
    app: &App,
    real: bool,
    height: Length,
    wide: bool,
) -> Element<'_, Message> {
    let hosting = app.host.is_open();
    let visiting = app.guest.is_some();
    let blocked = server_down(app) || hosting || visiting;
    let ready = is_valid_room_code(&app.home.code) && !blocked;
    let header = column![
        ui::one_line(t!("home-join-title"), |content| {
            ui::heading(content).line_height(LineHeight::Absolute(ui::px(24.0)))
        }),
        ui::one_line(t!("home-join-text"), |content| {
            ui::secondary(content).line_height(LineHeight::Absolute(ui::px(18.0)))
        }),
    ]
    .spacing(2);
    let mut notes = Column::new().spacing(space::XXS);
    let error = app
        .home
        .code_error
        .as_deref()
        .or(app.home.join_failure.map(joining::sentence));
    if let Some(error) = error {
        notes = notes.push(
            row![
                icon_with(Icon::CircleAlert, 14.0, SvgClass::Tone(Tone::Error)),
                text(error)
                    .size(type_size::SECONDARY)
                    .class(TextClass::Tone(Tone::Error))
                    .wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(6)
            .align_y(Alignment::Start),
        );
    }
    let why = join_reason(app);
    let pending = join_advisory(app);
    if let Some(why) = why.clone() {
        notes = notes.push(reason(why));
    }
    if pending {
        notes = notes.push(readiness::pending_line(checks::Side::Guest));
    }
    let field = code_input(app, real, !blocked);
    let footer = !wide && (error.is_some() || why.is_some() || pending);
    let (notes, below) = if footer {
        (Column::new(), Some(notes))
    } else {
        (notes, None)
    };
    let body: Element<'_, Message> = if wide {
        column![
            header,
            row![field, notes.width(Length::Fill)]
                .spacing(space::S)
                .align_y(Alignment::Center)
                .height(Length::Fixed(CODE_INPUT_HEIGHT))
        ]
        .spacing(space::S)
        .into()
    } else {
        column![header, field, notes].spacing(space::S).into()
    };
    let inset = BLOCK_PADDING.top - space::S;
    let body = container(body)
        .padding(Padding {
            top: inset,
            right: 0.0,
            bottom: inset,
            left: BLOCK_PADDING.left - space::M,
        })
        .height(height);
    let enter = ui::button_with(
        Kind::Normal,
        t!("home-enter"),
        Some(Icon::LogIn),
        (real && ready).then(|| on(Msg::Join)),
    );
    let centring = (CODE_INPUT_HEIGHT - size::CONTROL) / 2.0;
    let fills = height == Length::Fill;
    let stub = container(enter).padding(Padding {
        top: inset + JOIN_HEADER + space::S + centring,
        bottom: if fills { 0.0 } else { inset + centring },
        ..Padding::ZERO
    });
    let stub = if fills {
        stub.height(Length::Fill)
    } else {
        stub
    };
    match below {
        Some(notes) => ui::ticket_with_footer(body, stub, notes, height),
        None => ui::ticket_with_height(body, stub, height),
    }
}
