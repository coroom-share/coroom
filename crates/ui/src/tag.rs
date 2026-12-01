use iced_core::Padding;
use iced_core::alignment::{Horizontal, Vertical};
use iced_core::text::Wrapping;
use iced_widget::{container, text};

use crate::Element;
use crate::font::SEMIBOLD;
use crate::style::ContainerClass;
use crate::theme::Tone;
use crate::tokens::text as type_size;
use crate::widget::{cap_centered, one_line};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Live,
    Later,
}

impl When {
    pub fn tone(self) -> Tone {
        match self {
            When::Live => Tone::Success,
            When::Later => Tone::Neutral,
        }
    }
}

pub fn tag<'a, M: 'a>(when: When, label: impl text::IntoFragment<'a>) -> Element<'a, M> {
    const SIZE: f32 = type_size::CAPTION - 1.0;
    const LINE: text::LineHeight = text::LineHeight::Absolute(iced_core::Pixels(14.0));
    let label = one_line(label.into_fragment().into_owned(), |label| {
        text(label)
            .size(SIZE)
            .font(SEMIBOLD)
            .line_height(LINE)
            .wrapping(Wrapping::None)
    });
    container(cap_centered(label, SIZE))
        .padding(Padding::from([2.0, 8.0]))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .class(ContainerClass::Badge(when.tone()))
        .into()
}

pub fn live<'a, M: 'a>(label: impl text::IntoFragment<'a>) -> Element<'a, M> {
    tag(When::Live, label)
}

pub fn later<'a, M: 'a>(label: impl text::IntoFragment<'a>) -> Element<'a, M> {
    tag(When::Later, label)
}

pub fn column<'a, M: 'a>(
    labels: &[(When, &'a str)],
    current: Option<(When, &'a str)>,
) -> Element<'a, M> {
    crate::widget::reserve(
        labels.iter().map(|(when, label)| tag(*when, *label)),
        current.map(|(when, label)| tag(when, label)),
    )
    .into()
}
