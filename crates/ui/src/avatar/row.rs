use iced_core::{Alignment, Length};
use iced_widget::{Column, Row, container, text};

use super::{RING_PADDING, SeatNames, SeatRow, Seated, ringed_lamp, seat_plan};
use crate::font::UI;
use crate::style::{Surface, TextClass};
use crate::tokens::{seat, space, text as type_size};
use crate::widget::{one_line, seat_outline, with_tooltip};
use crate::{Element, Theme};

pub fn seat_row<'a, M: 'a>(
    theme: &Theme,
    people: &[Seated<'_>],
    options: SeatRow,
) -> Element<'a, M> {
    let SeatRow {
        side,
        min,
        max,
        names,
        on,
    } = options;
    let plan = seat_plan(people.len(), min, max);
    let slot_width = match names {
        SeatNames::Below => seat::LABEL.max(side + 2.0 * RING_PADDING),
        SeatNames::Hidden | SeatNames::Tooltip => side + 2.0 * RING_PADDING,
    };
    let name_class = match on {
        Surface::Overlay => TextClass::OverlaySecondary,
        _ => TextClass::Secondary,
    };
    let place = |seat: Element<'a, M>, label: Option<String>| -> Element<'a, M> {
        let mut column = Column::new()
            .spacing(space::XXS)
            .width(Length::Fixed(slot_width))
            .align_x(Alignment::Center)
            .push(seat);
        if let Some(label) = label {
            column = column.push(one_line(label, move |content| {
                text(content)
                    .size(type_size::CAPTION)
                    .font(UI)
                    .class(name_class)
            }));
        }
        column.into()
    };
    let mut seats: Vec<Element<'a, M>> = Vec::with_capacity(plan.seats());
    for person in &people[..plan.shown] {
        let seat = ringed_lamp(
            theme,
            person.name,
            person.picture,
            side,
            person.talking,
            person.lamp,
            on,
        );
        seats.push(match names {
            SeatNames::Hidden => place(seat, None),
            SeatNames::Tooltip => place(with_tooltip(seat, person.name.to_owned()), None),
            SeatNames::Below => place(seat, Some(person.name.to_owned())),
        });
    }
    if plan.more > 0 {
        let rest = people[plan.shown..]
            .iter()
            .map(|person| person.name)
            .collect::<Vec<_>>()
            .join(", ");
        let seat: Element<'a, M> = container(seat_outline(format!("+{}", plan.more), side, on))
            .padding(RING_PADDING)
            .into();
        seats.push(place(with_tooltip(seat, rest), None));
    }
    for number in plan.free_numbers() {
        seats.push(place(
            container(seat_outline(number.to_string(), side, on))
                .padding(RING_PADDING)
                .into(),
            None,
        ));
    }
    Row::with_children(seats)
        .spacing(space::XS)
        .align_y(Alignment::Start)
        .wrap()
        .vertical_spacing(space::XS)
        .into()
}
