use iced_core::alignment::{Horizontal, Vertical};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding, Vector};
use iced_widget::{
    Column, Row, Space, center, column, container, mouse_area, opaque, row, stack, text,
};

use super::heading;
use crate::Element;
use crate::animate::{Shift, button};
use crate::font::SEMIBOLD;
use crate::icon::{Icon, icon_with};
use crate::style::{ButtonClass, ContainerClass, SvgClass};
use crate::theme::Tone;
use crate::tokens::{size, space as gap, text as type_size};

fn tone_icon(tone: Tone) -> Icon {
    match tone {
        Tone::Info | Tone::Neutral => Icon::Info,
        Tone::Success => Icon::CircleCheck,
        Tone::Warning => Icon::Warning,
        Tone::Error => Icon::CircleAlert,
        Tone::Live => Icon::Radio,
    }
}

pub fn banner<'a, M: Clone + 'a>(
    tone: Tone,
    message: impl text::IntoFragment<'a>,
    action: Option<(&'a str, M)>,
) -> Element<'a, M> {
    let mut line = row![
        icon_with(tone_icon(tone), 18.0, SvgClass::Tone(tone)),
        text(message)
            .size(type_size::BODY)
            .width(Length::Fill)
            .wrapping(Wrapping::WordOrGlyph)
    ]
    .spacing(gap::S)
    .align_y(Alignment::Center);
    if let Some((label, message)) = action {
        line = line.push(
            button(text(label).size(type_size::BODY).font(SEMIBOLD))
                .padding(Padding::from([6.0, 12.0]))
                .class(ButtonClass::Flat)
                .on_press(message),
        );
    }
    container(line)
        .padding(Padding::from([10.0, 14.0]))
        .width(Length::Fill)
        .class(ContainerClass::Banner(tone))
        .into()
}

pub fn toast<'a, M: 'a>(tone: Tone, message: impl text::IntoFragment<'a>) -> Element<'a, M> {
    let svg = match tone {
        Tone::Neutral => SvgClass::Overlay,
        tone => SvgClass::OverlayTone(tone),
    };
    container(
        row![
            icon_with(tone_icon(tone), 18.0, svg),
            text(message).size(type_size::BODY)
        ]
        .spacing(gap::S)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([10.0, 16.0]))
    .max_width(560)
    .class(ContainerClass::Toast)
    .into()
}

pub fn with_toasts<'a, M: 'a>(
    base: impl Into<Element<'a, M>>,
    toasts: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let stacked = Column::with_children(toasts).align_x(Alignment::End);
    stack![
        base.into(),
        container(stacked)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Right)
            .align_y(Vertical::Bottom)
            .padding(Padding {
                top: 0.0,
                right: gap::L,
                bottom: gap::L - gap::XS,
                left: gap::M,
            })
    ]
    .into()
}

pub fn dialog<'a, M: 'a>(
    title_text: impl text::IntoFragment<'a>,
    content: impl Into<Element<'a, M>>,
    actions: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    container(
        column![
            heading(title_text),
            content.into(),
            Row::with_children(actions)
                .spacing(gap::XS)
                .width(Length::Fill)
                .align_y(Alignment::Center)
        ]
        .spacing(gap::M),
    )
    .padding(gap::L)
    .max_width(size::NARROW)
    .class(ContainerClass::Dialog)
    .into()
}

pub fn modal<'a, M: Clone + 'a>(
    base: impl Into<Element<'a, M>>,
    dialog: Option<Element<'a, M>>,
    on_dismiss: M,
    shown: f32,
    slide: f32,
) -> Element<'a, M> {
    let overlay: Element<'a, M> = match dialog {
        Some(dialog) => opaque(
            mouse_area(
                center(opaque(Shift::new(
                    dialog,
                    Vector::new(0.0, slide * (1.0 - shown)),
                )))
                .padding(gap::L)
                .class(ContainerClass::Scrim(shown)),
            )
            .on_press(on_dismiss),
        ),
        None => Space::new().width(0).height(0).into(),
    };
    stack![base.into(), overlay].into()
}
