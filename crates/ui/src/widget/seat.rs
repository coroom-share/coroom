use iced_core::Length;
use iced_core::text::Wrapping;
use iced_widget::{container, text};

use crate::font::SEMIBOLD;
use crate::style::{ContainerClass, Surface};
use crate::tokens::seat;
use crate::{Element, Theme};

pub fn initials(name: &str) -> String {
    let mut out: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    if out.is_empty() {
        out.push('?');
    }
    out
}

pub fn avatar<'a, M: 'a>(theme: &Theme, name: &str, side: f32) -> Element<'a, M> {
    let (background, text_color) = theme.palette.avatar(name);
    container(
        text(initials(name))
            .size((side * seat::INITIALS).round())
            .font(SEMIBOLD)
            .wrapping(Wrapping::None),
    )
    .center_x(Length::Fixed(side))
    .center_y(Length::Fixed(side))
    .class(ContainerClass::Seat {
        background,
        text: text_color,
        side,
    })
    .into()
}

pub fn empty_seat<'a, M: 'a>(number: usize, side: f32) -> Element<'a, M> {
    empty_seat_on(number, side, Surface::Card)
}

pub fn empty_seat_on<'a, M: 'a>(number: usize, side: f32, on: Surface) -> Element<'a, M> {
    seat_outline(number.to_string(), side, on)
}

pub fn vacant_seat<'a, M: 'a>(side: f32, on: Surface) -> Element<'a, M> {
    seat_outline(String::new(), side, on)
}

pub(crate) fn seat_outline<'a, M: 'a>(label: String, side: f32, on: Surface) -> Element<'a, M> {
    container(
        text(label)
            .size((side * seat::NUMBER).round())
            .font(SEMIBOLD)
            .wrapping(Wrapping::None),
    )
    .center_x(Length::Fixed(side))
    .center_y(Length::Fixed(side))
    .class(ContainerClass::SeatEmpty { side, on })
    .into()
}
