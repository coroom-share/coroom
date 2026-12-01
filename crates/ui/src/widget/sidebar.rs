use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Column, Row, column, container, row, rule, space, text};

use super::{secondary, status_badge, strong};
use crate::Element;
use crate::animate::button;
use crate::font::{SEMIBOLD, UI};
use crate::icon::{Icon, icon_with};
use crate::style::{ButtonClass, ContainerClass, SvgClass};
use crate::theme::Tone;
use crate::tokens::{size, space as gap, text as type_size};

#[derive(Debug, Clone)]
pub struct NavItem<M> {
    pub icon: Icon,
    pub label: String,
    pub selected: bool,
    pub on_press: M,
    pub badge: Option<String>,
}

pub fn sidebar<'a, M: Clone + 'a>(
    header: Element<'a, M>,
    items: Vec<NavItem<M>>,
    footer: Element<'a, M>,
) -> Element<'a, M> {
    let entries = items.into_iter().map(|item| {
        let glyph = if item.selected {
            SvgClass::Accent
        } else {
            SvgClass::Text
        };
        let mut line = row![
            icon_with(item.icon, 18.0, glyph),
            text(item.label)
                .size(type_size::BODY)
                .font(if item.selected { SEMIBOLD } else { UI })
                .width(Length::Fill)
        ]
        .spacing(gap::S)
        .align_y(Alignment::Center);
        if let Some(badge) = item.badge {
            line = line.push(status_badge(Tone::Info, badge));
        }
        button(line)
            .padding(Padding::from([8.0, 12.0]))
            .width(Length::Fill)
            .class(ButtonClass::Nav {
                selected: item.selected,
            })
            .on_press(item.on_press)
            .into()
    });
    container(
        column![
            header,
            Column::with_children(entries).spacing(2),
            space::vertical(),
            footer
        ]
        .spacing(gap::M)
        .height(Length::Fill),
    )
    .padding(gap::S)
    .width(Length::Fixed(size::SIDEBAR))
    .height(Length::Fill)
    .class(ContainerClass::Sidebar)
    .into()
}

pub fn list_row<'a, M: 'a>(
    leading: Option<Element<'a, M>>,
    title_text: impl text::IntoFragment<'a>,
    subtitle: Option<String>,
    trailing: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let mut texts = column![strong(title_text).wrapping(Wrapping::WordOrGlyph)].spacing(2);
    if let Some(subtitle) = subtitle {
        texts = texts.push(secondary(subtitle).wrapping(Wrapping::WordOrGlyph));
    }
    let mut line = Row::new().spacing(gap::S).align_y(Alignment::Center);
    if let Some(leading) = leading {
        line = line.push(leading);
    }
    line = line.push(texts.width(Length::Fill));
    for element in trailing {
        line = line.push(element);
    }
    container(line)
        .padding(Padding::from([10.0, 16.0]))
        .width(Length::Fill)
        .into()
}

pub fn boxed_list<'a, M: 'a>(rows: Vec<Element<'a, M>>) -> Element<'a, M> {
    let mut list = Column::new();
    let count = rows.len();
    for (index, element) in rows.into_iter().enumerate() {
        list = list.push(element);
        if index + 1 < count {
            list = list.push(rule::horizontal(1));
        }
    }
    container(list)
        .width(Length::Fill)
        .class(ContainerClass::Card)
        .into()
}
