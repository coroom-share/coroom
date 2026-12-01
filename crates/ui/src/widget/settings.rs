use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Row, column, container, row, text};

use super::{body, boxed_list, icon_button, mono, secondary, strong};
use crate::Element;
use crate::icon::Icon;
use crate::style::ContainerClass;
use crate::tokens::{space as gap, text as type_size};

pub fn section<'a, M: 'a>(
    title_text: impl text::IntoFragment<'a>,
    description: Option<String>,
    rows: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    section_with(title_text, description, None, rows)
}

pub fn section_with<'a, M: 'a>(
    title_text: impl text::IntoFragment<'a>,
    description: Option<String>,
    trailing: Option<Element<'a, M>>,
    rows: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let mut header = column![strong(title_text)].spacing(2);
    if let Some(description) = description {
        header = header.push(secondary(description).wrapping(Wrapping::WordOrGlyph));
    }
    let header: Element<'a, M> = match trailing {
        Some(trailing) => row![header.width(Length::Fill), trailing]
            .spacing(gap::S)
            .align_y(Alignment::End)
            .into(),
        None => header.into(),
    };
    column![header, boxed_list(rows)].spacing(gap::XS).into()
}

pub fn setting_row<'a, M: 'a>(
    title_text: impl text::IntoFragment<'a>,
    below: Option<Element<'a, M>>,
    when: Option<Element<'a, M>>,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let mut texts = column![body(title_text)].spacing(2);
    if let Some(below) = below {
        texts = texts.push(below);
    }
    let mut line = Row::new()
        .spacing(gap::M)
        .align_y(Alignment::Center)
        .push(texts.width(Length::Fill));
    if let Some(when) = when {
        line = line.push(when);
    }
    line.push(control.into())
        .padding(Padding::from([10.0, 16.0]))
        .into()
}

pub fn pref_row<'a, M: 'a>(
    title_text: impl text::IntoFragment<'a>,
    subtitle: Option<String>,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    setting_row(
        title_text,
        subtitle.map(|subtitle| secondary(subtitle).wrapping(Wrapping::WordOrGlyph).into()),
        None,
        control,
    )
}

pub fn pref_row_with<'a, M: 'a>(
    title_text: impl text::IntoFragment<'a>,
    below: impl Into<Element<'a, M>>,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    setting_row(title_text, Some(below.into()), None, control)
}

pub fn copy_field<'a, M: Clone + 'a>(value: &'a str, on_copy: M) -> Element<'a, M> {
    row![
        container(mono(value, type_size::SECONDARY).wrapping(Wrapping::WordOrGlyph))
            .padding(Padding::from([8.0, 12.0]))
            .width(Length::Fill)
            .class(ContainerClass::Code),
        icon_button(Icon::Copy, "Copiar", Some(on_copy))
    ]
    .spacing(gap::XS)
    .align_y(Alignment::Center)
    .into()
}
