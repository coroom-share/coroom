use iced_core::alignment::{Horizontal, Vertical};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{center, container, row, stack, text};

use super::{RAIL_GLYPH, RAIL_ITEM, RailItem, rail_count, rail_glyph_id, rail_tooltip};
use crate::Element;
use crate::animate::button;
use crate::font::{SEMIBOLD, UI};
use crate::style::ButtonClass;
use crate::tokens::{space as gap, text as type_size};
use crate::widget::{reserve, slot};

pub(super) fn rail_entry<'a, M: Clone + 'a>(
    item: RailItem<'a, M>,
    index: usize,
    selected: bool,
    wide: bool,
) -> Element<'a, M> {
    let RailItem {
        glyph,
        label,
        tip,
        mark,
        count,
        on_press,
    } = item;
    let glyph = stack![
        container(glyph)
            .id(rail_glyph_id(index))
            .center_x(Length::Fixed(RAIL_GLYPH))
            .center_y(Length::Fixed(RAIL_GLYPH)),
        container(slot(mark))
            .width(Length::Fixed(RAIL_GLYPH))
            .height(Length::Fixed(RAIL_GLYPH))
            .align_x(Horizontal::Right)
            .align_y(Vertical::Top),
    ];
    let count = count.map(rail_count);
    let content: Element<'a, M> = if wide {
        row![
            glyph,
            text(label)
                .size(type_size::BODY)
                .font(if selected { SEMIBOLD } else { UI })
                .wrapping(Wrapping::None)
                .width(Length::Fill),
            reserve([rail_count("88")], count).align_x(Horizontal::Right)
        ]
        .spacing(gap::S)
        .align_y(Alignment::Center)
        .into()
    } else {
        stack![
            center(glyph),
            container(slot(count))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Right)
                .align_y(Vertical::Bottom),
        ]
        .into()
    };
    let control = button(
        container(content)
            .height(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(if wide {
        Length::Fill
    } else {
        Length::Fixed(RAIL_ITEM)
    })
    .height(Length::Fixed(RAIL_ITEM))
    .padding(if wide {
        Padding::from([0.0, gap::XS])
    } else {
        Padding::from(2.0)
    })
    .class(ButtonClass::Segment { selected })
    .on_press(on_press);
    rail_tooltip(control, tip)
}
