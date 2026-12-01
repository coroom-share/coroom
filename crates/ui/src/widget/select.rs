use std::borrow::{Borrow, Cow};

use iced_core::alignment::Horizontal;
use iced_core::text::Wrapping;
use iced_core::{Length, Padding};
use iced_widget::{Row, container, pick_list, text};

use super::reserve;
use crate::Element;
use crate::animate::button;
use crate::font::{SEMIBOLD, UI};
use crate::release::release_to_pick;
use crate::style::{ButtonClass, ContainerClass};
use crate::tokens::text as type_size;

pub fn select<'a, T, M>(
    options: impl Borrow<[T]> + 'a,
    selected: Option<T>,
    on_select: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: Clone + 'a,
{
    release_to_pick(
        pick_list(options, selected, on_select)
            .padding(Padding::from([8.0, 12.0]))
            .text_size(type_size::BODY)
            .font(UI),
    )
    .into()
}

pub fn menu<'a, T, M>(
    actions: Vec<T>,
    label: &'a str,
    on_action: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: Clone + 'a,
{
    release_to_pick(
        pick_list(actions, None::<T>, on_action)
            .placeholder(label)
            .padding(Padding::from([6.0, 10.0]))
            .text_size(type_size::SECONDARY)
            .font(UI),
    )
    .into()
}

pub fn select_fixed<'a, T, M>(
    options: impl Borrow<[T]> + 'a,
    selected: Option<T>,
    on_select: impl Fn(T) -> M + 'a,
    width: f32,
) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: Clone + 'a,
{
    release_to_pick(
        pick_list(options, selected, on_select)
            .padding(Padding::from([8.0, 12.0]))
            .text_size(type_size::BODY)
            .font(UI)
            .width(Length::Fixed(width)),
    )
    .into()
}

pub fn ellipsize(text: &str, max: usize) -> Cow<'_, str> {
    if text.chars().count() <= max {
        return text.into();
    }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", kept.trim_end()).into()
}

pub fn segmented<'a, M: Clone + 'a>(options: Vec<(String, M, bool)>) -> Element<'a, M> {
    let chosen = options.iter().position(|(_, _, selected)| *selected);
    let buttons = options.into_iter().map(|(label, message, selected)| {
        let write = |label: String, weight| -> Element<'a, M> {
            text(label)
                .size(type_size::BODY)
                .font(weight)
                .wrapping(Wrapping::None)
                .into()
        };
        button(
            reserve(
                [write(label.clone(), SEMIBOLD)],
                Some(write(label, if selected { SEMIBOLD } else { UI })),
            )
            .align_x(Horizontal::Center),
        )
        .padding(Padding::from([6.0, 14.0]))
        .class(ButtonClass::Segment { selected })
        .on_press(message)
        .into()
    });
    container(crate::animate::Segments::new(
        Row::with_children(buttons).spacing(2),
        chosen,
        ButtonClass::SegmentThumb,
    ))
    .padding(3)
    .class(ContainerClass::Segmented)
    .into()
}
