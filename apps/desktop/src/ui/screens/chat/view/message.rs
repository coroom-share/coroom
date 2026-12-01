use super::*;
use iced_widget::column;

pub(super) const AUTHOR_SEAT: f32 = 28.0;

pub(super) fn message_row<'a>(
    app: &'a App,
    look: Look,
    line: &'a ChatLine,
    pieces: &'a [Piece],
    clock: &'a str,
    you: Option<&'a str>,
) -> Element<'a, Message> {
    let shown = author_name(line, None);
    let seed = if line.own {
        you.map_or_else(|| shown.clone(), str::to_owned)
    } else {
        shown.clone()
    };
    let name = if line.own {
        text(t!("chat-your"))
            .size(type_size::SECONDARY)
            .font(coroom_ui::font::SEMIBOLD)
            .class(TextClass::Custom(look.accent))
    } else {
        text(shown)
            .size(type_size::SECONDARY)
            .font(coroom_ui::font::SEMIBOLD)
            .class(look.primary())
    };
    let note = |content: &'a str| {
        text(content)
            .size(type_size::CAPTION)
            .class(look.secondary())
            .wrapping(Wrapping::None)
    };
    let mut who = row![name.wrapping(Wrapping::None)]
        .spacing(space::XS)
        .align_y(Alignment::Center);
    if line.author.guest == 0 {
        who = who.push(note(t!("chat-host")));
    }
    who = who.push(note(clock));
    let bubble = container(column![who, message_text(app, look, &line.text, pieces)].spacing(2))
        .padding(Padding::from([6.0, 10.0]))
        .class(look.bubble(line.own));
    let (body, copy_side): (Element<'a, Message>, iced_core::alignment::Horizontal) = if line.own {
        (
            container(bubble)
                .align_right(Length::Fill)
                .padding(Padding {
                    left: AUTHOR_SEAT + space::XS,
                    ..Padding::ZERO
                })
                .into(),
            iced_core::alignment::Horizontal::Left,
        )
    } else {
        (
            row![
                avatars::view(
                    app,
                    &seed,
                    avatars::of_member(app, line.author.guest, line.own),
                    AUTHOR_SEAT,
                ),
                bubble
            ]
            .spacing(space::XS)
            .width(Length::Fill)
            .into(),
            iced_core::alignment::Horizontal::Right,
        )
    };
    let copy = container(ui::icon_button(
        Icon::Copy,
        t!("chat-copy-message"),
        Some(Message::Copy(line.text.clone())),
    ))
    .width(Length::Fill)
    .align_x(copy_side);
    mouse_area(hover(body, copy))
        .on_right_press(Message::Copy(line.text.clone()))
        .into()
}

pub(super) fn message_text<'a>(
    app: &App,
    look: Look,
    content: &'a str,
    pieces: &'a [Piece],
) -> Element<'a, Message> {
    let links = pieces
        .iter()
        .filter_map(|piece| Some((piece.range.clone(), piece.link.clone()?)));
    let selection = app.theme.palette.accent_bg.alpha(match look.surface {
        Surface::Overlay => 0.45,
        Surface::Window => 0.35,
    });
    selectable(content)
        .links(links)
        .width(Length::Shrink)
        .size(type_size::BODY)
        .class(look.primary())
        .link_color(look.accent)
        .selection(selection)
        .on_link(Message::OpenUrl)
        .on_copy(Message::Copy)
        .into()
}

pub(super) fn system_row<'a>(
    look: Look,
    spans: &'a [(String, bool)],
    clock: &'a str,
) -> Element<'a, Message> {
    let mut pieces: Vec<Span<'a, String, Font>> = spans
        .iter()
        .map(|(piece, bold)| {
            let piece = span(piece.as_str());
            if *bold {
                piece.font(coroom_ui::font::SEMIBOLD)
            } else {
                piece
            }
        })
        .collect();
    pieces.push(span(" · "));
    pieces.push(span(clock));
    container(
        rich_text(pieces)
            .on_link_click(Message::OpenUrl)
            .size(type_size::CAPTION)
            .class(look.secondary())
            .align_x(Alignment::Center)
            .wrapping(Wrapping::WordOrGlyph)
            .width(Length::Fill),
    )
    .padding(Padding::from([2.0, 0.0]))
    .width(Length::Fill)
    .into()
}
