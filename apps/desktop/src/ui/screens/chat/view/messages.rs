use iced_core::widget::Id;
use iced_core::widget::operation::{Operation, scrollable as scrolling};
use iced_widget::column;

use super::*;

const LIST_ID: &str = "chat-messages";

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Older,
    Entry(u64),
    Outgoing(u64),
}

pub(super) fn messages<'a>(app: &'a App, look: Look) -> Element<'a, Message> {
    let outgoing = &app.chat.pictures.outgoing;
    if app.chat.entries.is_empty() && outgoing.is_empty() {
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
    let entries = &app.chat.entries;
    let hidden = if app.chat.show_all {
        0
    } else {
        entries.len().saturating_sub(ENTRIES_SHOWN)
    };
    let mut list =
        iced_widget::keyed::Column::with_capacity(entries.len() - hidden + outgoing.len() + 1)
            .spacing(space::XS)
            .padding(Padding::from([space::S, space::M]));
    if hidden > 0 {
        list = list.push(
            Key::Older,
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
    for listed in app.chat.listed(hidden) {
        let (key, line) = match listed {
            Listed::Outgoing(item) => (Key::Outgoing(item.ticket), outgoing_row(app, look, item)),
            Listed::Entry(entry) => (Key::Entry(entry.seq()), entry_row(app, look, entry)),
        };
        list = list.push(key, keyed_item(line));
    }
    scrollable(list)
        .id(LIST_ID)
        .anchor_bottom()
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn entry_row<'a>(app: &'a App, look: Look, entry: &'a Entry) -> Element<'a, Message> {
    match entry {
        Entry::Message {
            line,
            pieces,
            clock,
            ..
        } => message_row(app, look, line, pieces, clock),
        Entry::System { spans, clock, .. } => system_row(look, spans, clock),
    }
}

pub fn to_the_end() -> impl Operation {
    let end = scrolling::RelativeOffset {
        x: None,
        y: Some(0.0),
    };
    scrolling::snap_to(Id::new(LIST_ID), end)
}

pub(super) fn keyed_item<'a>(row: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Column::with_children([row.into()]).into()
}
