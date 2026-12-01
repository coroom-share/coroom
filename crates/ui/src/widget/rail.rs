mod entry;

use iced_core::alignment::{Horizontal, Vertical};
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Column, column, container, space, text, tooltip};

use super::{badge_text, cap_centered, figure_centered, slot};
use crate::Element;
use crate::font::UI;
use crate::style::{ButtonClass, ContainerClass};
use crate::theme::Tone;
use crate::tokens::{size, space as gap, text as type_size};
use entry::rail_entry;

pub const RAIL_ITEM: f32 = size::CONTROL + gap::XS;

pub const RAIL_GLYPH: f32 = 28.0;

pub const RAIL_NARROW: f32 = RAIL_ITEM + 2.0 * gap::XS;

pub const RAIL_WIDE: f32 = size::SIDEBAR - gap::XL;

pub const RAIL_WIDE_FROM: f32 = RAIL_WIDE + size::CONTENT + size::SIDEBAR;

pub fn rail_is_wide(width: f32) -> bool {
    width >= RAIL_WIDE_FROM
}

pub struct RailItem<'a, M> {
    pub glyph: Element<'a, M>,
    pub label: String,
    pub tip: String,
    pub mark: Option<Element<'a, M>>,
    pub count: Option<String>,
    pub on_press: M,
}

pub fn rail_count<'a, M: 'a>(count: impl Into<String>) -> Element<'a, M> {
    container(cap_centered(
        figure_centered(badge_text, count, &["88"]),
        type_size::CAPTION,
    ))
    .padding(Padding::from([0.0, 5.0]))
    .align_x(Horizontal::Center)
    .align_y(Vertical::Center)
    .class(ContainerClass::Badge(Tone::Neutral))
    .into()
}

pub fn rail_glyph_id(index: usize) -> iced_widget::Id {
    iced_widget::Id::from(format!("rail-glyph-{index}"))
}

pub fn rail_tooltip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    tip: impl text::IntoFragment<'a>,
) -> Element<'a, M> {
    tooltip(
        content,
        container(text(tip).size(type_size::CAPTION).font(UI))
            .padding(Padding::from([4.0, 8.0]))
            .class(ContainerClass::Toast),
        tooltip::Position::Right,
    )
    .gap(gap::XS)
    .into()
}

pub fn rail<'a, M: Clone + 'a>(
    header: Element<'a, M>,
    top: Vec<RailItem<'a, M>>,
    footer: Option<Element<'a, M>>,
    bottom: Vec<RailItem<'a, M>>,
    selected: Option<usize>,
    wide: bool,
) -> Element<'a, M> {
    let first = top.len();
    let mut entries: Vec<Element<'a, M>> = Vec::new();
    for (index, item) in top.into_iter().enumerate() {
        entries.push(rail_entry(item, index, selected == Some(index), wide));
    }
    entries.push(space::vertical().into());
    entries.push(
        container(slot(footer))
            .width(Length::Fill)
            .align_x(Horizontal::Center)
            .into(),
    );
    let stops: Vec<usize> = (0..first)
        .chain((0..bottom.len()).map(|index| first + 2 + index))
        .collect();
    for (index, item) in bottom.into_iter().enumerate() {
        entries.push(rail_entry(
            item,
            first + index,
            selected == Some(first + index),
            wide,
        ));
    }
    let entries = Column::with_children(entries)
        .spacing(2)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(if wide {
            Alignment::Start
        } else {
            Alignment::Center
        });
    container(
        column![
            container(header)
                .width(Length::Fill)
                .height(Length::Fixed(RAIL_ITEM))
                .align_x(if wide {
                    Horizontal::Left
                } else {
                    Horizontal::Center
                })
                .align_y(Vertical::Center)
                .padding(Padding::from([0.0, if wide { gap::XS } else { 0.0 }])),
            crate::animate::Segments::new(entries, selected, ButtonClass::Nav { selected: true })
                .stops(stops),
        ]
        .spacing(gap::XS)
        .height(Length::Fill),
    )
    .padding(Padding::from([gap::XS, gap::XS]))
    .width(Length::Fixed(if wide { RAIL_WIDE } else { RAIL_NARROW }))
    .height(Length::Fill)
    .class(ContainerClass::Sidebar)
    .into()
}
