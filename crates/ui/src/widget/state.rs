use iced_core::alignment::Horizontal;
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Column, Row, Space, column, container, progress_bar, row, text};

use super::{Kind, button_with, caption, secondary, strong};
use crate::Element;
use crate::font::SEMIBOLD;
use crate::icon::{Icon, icon_with};
use crate::style::{ContainerClass, ProgressClass, SvgClass};
use crate::theme::Tone;
use crate::tokens::{size, space as gap, text as type_size};

pub fn progress<'a, M: 'a>(
    label: impl text::IntoFragment<'a>,
    value: Option<f32>,
    phase: f32,
) -> Element<'a, M> {
    let value = value.unwrap_or_else(|| (phase.fract() * 1.2).min(1.0));
    column![
        secondary(label),
        progress_bar(0.0..=1.0, value)
            .girth(Length::Fixed(4.0))
            .class(ProgressClass::Accent)
    ]
    .spacing(6)
    .into()
}

pub fn empty_state<'a, M: 'a>(
    glyph: Icon,
    title_text: impl text::IntoFragment<'a>,
    explanation: impl text::IntoFragment<'a>,
    action: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut content = column![
        icon_with(glyph, 40.0, SvgClass::Secondary),
        strong(title_text),
        secondary(explanation)
            .align_x(Horizontal::Center)
            .wrapping(Wrapping::WordOrGlyph)
    ]
    .spacing(gap::XS)
    .align_x(Alignment::Center)
    .max_width(420);
    if let Some(action) = action {
        content = content.push(Space::new().height(Length::Fixed(gap::XS)));
        content = content.push(action);
    }
    container(content)
        .padding(gap::L)
        .center_x(Length::Fill)
        .into()
}

pub fn error_state<'a, M: Clone + 'a>(
    title_text: impl text::IntoFragment<'a>,
    cause: impl text::IntoFragment<'a>,
    action: Option<(&'a str, M)>,
) -> Element<'a, M> {
    let mut content = column![
        icon_with(Icon::CircleAlert, 40.0, SvgClass::Tone(Tone::Error)),
        strong(title_text),
        secondary(cause)
            .align_x(Horizontal::Center)
            .wrapping(Wrapping::WordOrGlyph)
    ]
    .spacing(gap::XS)
    .align_x(Alignment::Center)
    .max_width(460);
    if let Some((label, message)) = action {
        content = content.push(Space::new().height(Length::Fixed(gap::XS)));
        content = content.push(button_with(
            Kind::Normal,
            label,
            Some(Icon::Refresh),
            Some(message),
        ));
    }
    container(content)
        .padding(gap::L)
        .center_x(Length::Fill)
        .into()
}

pub fn skeleton<'a, M: 'a>(label: impl text::IntoFragment<'a>, rows: usize) -> Element<'a, M> {
    let widths = [0.55, 0.38, 0.47, 0.3];
    let lines = (0..rows).map(|index| {
        let width = widths[index % widths.len()];
        row![
            container(Space::new())
                .width(Length::Fixed(size::AVATAR))
                .height(Length::Fixed(size::AVATAR))
                .class(ContainerClass::Skeleton),
            column![
                container(Space::new())
                    .width(Length::FillPortion((width * 100.0) as u16))
                    .height(Length::Fixed(12.0))
                    .class(ContainerClass::Skeleton),
                container(Space::new())
                    .width(Length::FillPortion((width * 60.0) as u16))
                    .height(Length::Fixed(10.0))
                    .class(ContainerClass::Skeleton),
            ]
            .spacing(6)
            .width(Length::Fill)
        ]
        .spacing(gap::S)
        .align_y(Alignment::Center)
        .padding(Padding::from([10.0, 16.0]))
        .into()
    });
    column![
        caption(label),
        container(Column::with_children(lines))
            .width(Length::Fill)
            .class(ContainerClass::Card)
    ]
    .spacing(gap::XS)
    .into()
}

pub fn shortcut<'a, M: 'a>(keys: &[&'a str]) -> Element<'a, M> {
    let caps = keys.iter().map(|key| {
        container(text(*key).size(type_size::CAPTION).font(SEMIBOLD))
            .padding(Padding::from([1.0, 6.0]))
            .class(ContainerClass::Keycap)
            .into()
    });
    Row::with_children(caps)
        .spacing(gap::XXS)
        .align_y(Alignment::Center)
        .into()
}
