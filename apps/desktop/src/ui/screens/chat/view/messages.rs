use super::*;
use iced_widget::column;

pub(super) fn messages<'a>(app: &'a App, look: Look) -> Element<'a, Message> {
    if app.chat.entries.is_empty() {
        let (glyph, detail) = if app.chat.ready {
            (Icon::Lock, t!("chat-still-without-messages-detail"))
        } else {
            (Icon::Key, t!("chat-waiting-keys"))
        };
        return center(
            column![
                icon_with(
                    glyph,
                    size::ICON_LARGE,
                    match look.surface {
                        Surface::Overlay => SvgClass::Overlay,
                        Surface::Window => SvgClass::Secondary,
                    }
                ),
                text(t!("chat-still-without-messages"))
                    .size(type_size::BODY)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(look.primary()),
                text(detail)
                    .size(type_size::SECONDARY)
                    .class(look.secondary())
                    .align_x(iced_core::alignment::Horizontal::Center)
                    .wrapping(Wrapping::WordOrGlyph),
            ]
            .spacing(space::XS)
            .align_x(Alignment::Center)
            .max_width(260),
        )
        .padding(space::M)
        .into();
    }
    let you = app
        .account
        .as_ref()
        .map(|account| account.display_name.as_str());
    let entries = &app.chat.entries;
    let hidden = if app.chat.show_all {
        0
    } else {
        entries.len().saturating_sub(ENTRIES_SHOWN)
    };
    let mut list = iced_widget::keyed::Column::with_capacity(entries.len() - hidden + 1)
        .spacing(space::XS)
        .padding(Padding::from([space::S, space::M]));
    if hidden > 0 {
        list = list.push(
            u64::MAX,
            keyed_item(
                container(
                    ui::button_with(
                        Kind::Flat,
                        t!("chat-see-n-previous", count = hidden),
                        None,
                        Some(Message::Chat(Msg::ShowOlder)),
                    )
                    .width(Length::Fill),
                )
                .width(Length::Fill),
            ),
        );
    }
    for entry in &entries[hidden..] {
        list = list.push(
            entry.seq(),
            keyed_item(match entry {
                Entry::Message {
                    line,
                    pieces,
                    clock,
                    ..
                } => message_row(app, look, line, pieces, clock, you),
                Entry::System { spans, clock, .. } => system_row(look, spans, clock),
            }),
        );
    }
    scrollable(list)
        .anchor_bottom()
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

pub(super) fn keyed_item<'a>(row: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Column::with_children([row.into()]).into()
}
