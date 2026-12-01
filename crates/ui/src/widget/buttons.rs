use iced_core::{Alignment, Length, Padding};
use iced_widget::{center, container, row, text, tooltip};

use crate::Element;
use crate::animate::button;
use crate::font::{SEMIBOLD, UI};
use crate::icon::{Icon, icon_with};
use crate::style::{ButtonClass, ContainerClass, SvgClass};
use crate::theme::Tone;
use crate::tokens::{size, space as gap, text as type_size};

pub type Button<'a, M> = crate::animate::AnimatedButton<'a, M>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Normal,
    Flat,
    Link,
    Destructive,
    DestructiveFlat,
    DestructiveSoft,
}

impl Kind {
    fn class(self) -> ButtonClass {
        match self {
            Kind::Primary => ButtonClass::Primary,
            Kind::Normal => ButtonClass::Normal,
            Kind::Flat => ButtonClass::Flat,
            Kind::Link => ButtonClass::Link,
            Kind::Destructive => ButtonClass::Destructive,
            Kind::DestructiveFlat => ButtonClass::DestructiveFlat,
            Kind::DestructiveSoft => ButtonClass::DestructiveSoft,
        }
    }

    pub fn glyph(self, enabled: bool) -> SvgClass {
        if !enabled {
            return SvgClass::Disabled;
        }
        match self {
            Kind::Primary => SvgClass::OnAccent,
            Kind::Destructive => SvgClass::OnDestructive,
            Kind::Link => SvgClass::Accent,
            Kind::DestructiveFlat | Kind::DestructiveSoft => SvgClass::Tone(Tone::Error),
            Kind::Normal | Kind::Flat => SvgClass::Text,
        }
    }
}

pub fn button_with<'a, M: Clone + 'a>(
    kind: Kind,
    label: impl text::IntoFragment<'a>,
    leading: Option<Icon>,
    on_press: Option<M>,
) -> Button<'a, M> {
    let label = text(label).size(type_size::BODY).font(SEMIBOLD);
    let content: Element<'a, M> = match leading {
        Some(leading) => row![icon_with(leading, size::ICON, kind.glyph(on_press.is_some())), label]
            .spacing(gap::XS)
            .align_y(Alignment::Center)
            .into(),
        None => label.into(),
    };
    button(container(content).center_y(Length::Fixed(size::CONTROL - 16.0)))
        .padding(Padding::from([8.0, 16.0]))
        .class(kind.class())
        .on_press_maybe(on_press)
}

pub fn primary<'a, M: Clone + 'a>(
    label: impl text::IntoFragment<'a>,
    on_press: Option<M>,
) -> Button<'a, M> {
    button_with(Kind::Primary, label, None, on_press)
}

pub fn normal<'a, M: Clone + 'a>(
    label: impl text::IntoFragment<'a>,
    on_press: Option<M>,
) -> Button<'a, M> {
    button_with(Kind::Normal, label, None, on_press)
}

pub fn flat<'a, M: Clone + 'a>(
    label: impl text::IntoFragment<'a>,
    on_press: Option<M>,
) -> Button<'a, M> {
    button_with(Kind::Flat, label, None, on_press)
}

pub fn destructive<'a, M: Clone + 'a>(
    label: impl text::IntoFragment<'a>,
    on_press: Option<M>,
) -> Button<'a, M> {
    button_with(Kind::Destructive, label, None, on_press)
}

pub fn icon_button<'a, M: Clone + 'a>(
    glyph: Icon,
    description: impl text::IntoFragment<'a>,
    on_press: Option<M>,
) -> Element<'a, M> {
    let control = button(center(icon_with(
        glyph,
        size::ICON,
        Kind::Flat.glyph(on_press.is_some()),
    )))
        .width(Length::Fixed(size::CONTROL))
        .height(Length::Fixed(size::CONTROL))
        .padding(0)
        .class(ButtonClass::Flat)
        .press_scale(true)
        .on_press_maybe(on_press);
    with_tooltip(control, description)
}

pub fn with_tooltip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    tip: impl text::IntoFragment<'a>,
) -> Element<'a, M> {
    tooltip(
        content,
        container(text(tip).size(type_size::CAPTION).font(UI))
            .padding(Padding::from([4.0, 8.0]))
            .class(ContainerClass::Toast),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .into()
}
