use super::*;
use iced_widget::column;

pub(super) const AUTHOR_SEAT: f32 = 28.0;

const PICTURE_GAP: f32 = 4.0;

fn who<'a>(look: Look, name: Option<String>, host: bool, clock: &'a str) -> Element<'a, Message> {
    let class = match name {
        Some(_) => look.primary(),
        None => TextClass::Custom(look.accent),
    };
    let name = text(name.unwrap_or_else(|| t!("chat-your").to_owned()))
        .size(type_size::SECONDARY)
        .font(coroom_ui::font::SEMIBOLD)
        .class(class);
    let note = |content: &'a str| {
        text(content)
            .size(type_size::CAPTION)
            .class(look.secondary())
            .wrapping(Wrapping::None)
    };
    let mut line = row![name.wrapping(Wrapping::None)]
        .spacing(space::XS)
        .align_y(Alignment::Center);
    if host {
        line = line.push(note(t!("chat-host")));
    }
    line.push(note(clock)).into()
}

fn bubble<'a>(
    app: &'a App,
    look: Look,
    own: bool,
    who: Element<'a, Message>,
    (words, pieces): (&'a str, &'a [Piece]),
    picture: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut content = column![who].spacing(2);
    if !words.is_empty() {
        content = content.push(message_text(app, look, words, pieces));
    }
    if let Some(picture) = picture {
        content = content.push(container(picture).padding(Padding {
            top: PICTURE_GAP,
            ..Padding::ZERO
        }));
    }
    container(content)
        .padding(Padding::from([6.0, 10.0]))
        .class(look.bubble(own))
        .into()
}

fn on_the_right(bubble: Element<'_, Message>) -> Element<'_, Message> {
    container(bubble)
        .align_right(Length::Fill)
        .padding(Padding {
            left: AUTHOR_SEAT + space::XS,
            ..Padding::ZERO
        })
        .into()
}

pub(super) fn message_row<'a>(
    app: &'a App,
    look: Look,
    line: &'a ChatLine,
    pieces: &'a [Piece],
    clock: &'a str,
) -> Element<'a, Message> {
    let host = line.author.guest == 0;
    let shown = author_name(line, None);
    let who = who(look, (!line.own).then(|| shown.clone()), host, clock);
    let picture = line
        .image
        .as_ref()
        .map(|picture| received(app, look, picture));
    let words = (line.text.as_str(), pieces);
    let bubble = bubble(app, look, line.own, who, words, picture);
    let body = if line.own {
        on_the_right(bubble)
    } else {
        let photo = avatars::of_member(app, line.author.guest, line.own);
        row![avatars::view(app, &shown, photo, AUTHOR_SEAT), bubble]
            .spacing(space::XS)
            .width(Length::Fill)
            .into()
    };
    if line.text.is_empty() {
        return body;
    }
    let copy = container(ui::icon_button(
        Icon::Copy,
        t!("chat-copy-message"),
        Some(Message::Copy(line.text.clone())),
    ))
    .width(Length::Fill)
    .align_x(if line.own {
        iced_core::alignment::Horizontal::Left
    } else {
        iced_core::alignment::Horizontal::Right
    });
    mouse_area(hover(body, copy))
        .on_right_press(Message::Copy(line.text.clone()))
        .into()
}

pub(super) fn outgoing_row<'a>(
    app: &'a App,
    look: Look,
    item: &'a Outgoing,
) -> Element<'a, Message> {
    let host = app.guest.is_none();
    let who = who(look, None, host, &item.clock);
    let words = (item.text.as_str(), item.pieces.as_slice());
    let picture = unsent(app, look, item);
    on_the_right(bubble(app, look, true, who, words, Some(picture)))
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
