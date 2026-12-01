use super::*;
use iced_widget::column;

mod advanced;
mod audio;
mod devices;
mod guest_details;
mod guest_row;
mod header;
mod invite;
mod live;
mod own_row;
mod pad;
mod people;
mod people_list;
mod quality;
mod requests;
mod room_page;
mod room_source;
mod row_parts;
mod setup;
mod source;
mod ticket;
mod volume;

use advanced::*;
use audio::*;
use devices::*;
use guest_details::*;
use guest_row::*;
pub use header::*;
use invite::*;
pub(crate) use live::live_pill;
use live::*;
use own_row::*;
use pad::*;
pub use people::*;
use people_list::*;
use quality::*;
#[cfg(test)]
pub(super) use requests::request_kind;
use requests::*;
use room_page::*;
use room_source::*;
use row_parts::*;
use setup::*;
use source::*;
use ticket::*;
use volume::*;

pub(super) fn on(msg: Msg) -> Message {
    Message::Host(msg)
}

pub fn view(app: &App) -> Element<'_, Message> {
    match &app.host.room {
        Some(room) => room_view(app, room),
        None => setup(app),
    }
}

pub(super) fn tag<'a>(when: When) -> Element<'a, Message> {
    settings::when_column(applies(when))
}

pub(super) fn select_fill<'a, T>(
    options: Vec<T>,
    selected: Option<T>,
    on_select: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
{
    coroom_ui::release::release_to_pick(
        iced_widget::pick_list(options, selected, on_select)
            .padding(Padding::from([8.0, 12.0]))
            .text_size(type_size::BODY)
            .font(coroom_ui::font::UI)
            .width(Length::Fill),
    )
    .into()
}

pub(super) fn thumb<'a>(content: Element<'a, Message>, width: f32) -> Element<'a, Message> {
    container(content)
        .width(Length::Fixed(width))
        .height(Length::Fixed((width * 9.0 / 16.0).round()))
        .class(ContainerClass::Video)
        .into()
}

pub(super) fn placeholder<'a>(glyph: Icon, label: &'a str) -> Element<'a, Message> {
    container(
        column![
            icon_with(glyph, 24.0, SvgClass::Overlay),
            iced_widget::text(label)
                .size(type_size::CAPTION)
                .class(TextClass::Overlay)
                .align_x(iced_core::alignment::Horizontal::Center)
                .wrapping(Wrapping::WordOrGlyph)
        ]
        .spacing(space::XS)
        .align_x(Alignment::Center),
    )
    .padding(space::XS)
    .center(Length::Fill)
    .into()
}

pub(super) fn picked_label(target: &CaptureTarget) -> String {
    match target {
        CaptureTarget::Monitor { name, .. } if name.is_empty() => t!("host-monitor").to_owned(),
        CaptureTarget::Monitor { name, .. } => t!("host-monitor-size", size = name.as_str()),
        CaptureTarget::Window { title, .. } => t!("host-window-size", size = title.as_str()),
    }
}

pub(super) fn sharing_label(sharing: &Sharing) -> String {
    let target = sharing
        .picked
        .as_ref()
        .map(|picked| picked_label(&picked.target))
        .or_else(|| {
            sharing.target.as_ref().map(|target| match target {
                CaptureTarget::Monitor { name, .. } if !name.is_empty() => name.clone(),
                CaptureTarget::Window { title, .. } if !title.is_empty() => title.clone(),
                _ => picked_label(target),
            })
        });
    match (sharing.mode, target) {
        (ShareMode::Test, _) => t!("host-font-test").to_owned(),
        (ShareMode::Nothing, _) => t!("host-voice-only-and-chat").to_owned(),
        (_, Some(target)) => target,
        (ShareMode::Screen, None) => t!("host-mode-screen").to_owned(),
        (_, None) => t!("host-mode-window").to_owned(),
    }
}

pub(super) fn group_head<'a>(
    title: &'a str,
    note: Option<&'a str>,
    trailing: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut head = Row::new()
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .push(ui::strong(title).size(GROUP_TITLE).wrapping(Wrapping::None));
    if let Some(note) = note {
        head = head.push(ui::one_line(note, ui::caption));
    }
    head = head.push(ui::fill());
    if let Some(trailing) = trailing {
        head = head.push(trailing);
    }
    container(head)
        .center_y(Length::Fixed(size::CONTROL))
        .width(Length::Fill)
        .into()
}

pub(super) fn group<'a>(
    head: Element<'a, Message>,
    content: impl Into<Element<'a, Message>>,
) -> Column<'a, Message, coroom_ui::Theme> {
    column![head, content.into()].spacing(space::XXS)
}

pub(super) const GROUP_TITLE: f32 = 15.0;

pub(super) fn room_width(app: &App) -> f32 {
    let rail = if ui::rail_is_wide(app.window.width) {
        ui::RAIL_WIDE
    } else {
        ui::RAIL_NARROW
    };
    app.window.width - rail - (CHAT_WIDTH + space::M + space::S)
}

pub(super) fn content_width(app: &App) -> f32 {
    (room_width(app) - 2.0 * space::XL).min(size::CONTENT)
}

pub(super) const COMPACT_BELOW: f32 = 640.0;

pub(super) fn compact(app: &App) -> bool {
    room_width(app) < COMPACT_BELOW
}
