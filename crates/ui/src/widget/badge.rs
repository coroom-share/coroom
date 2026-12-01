use iced_core::alignment::{Horizontal, Vertical};
use iced_core::text::LineHeight;
use iced_core::{Alignment, Length, Padding, Pixels};
use iced_widget::{Space, container, row, text};

use super::{Text, one_line, steady};
use crate::Element;
use crate::animate::ToneFade;
use crate::font::SEMIBOLD;
use crate::icon::{Icon, icon_with};
use crate::style::{ContainerClass, SvgClass};
use crate::theme::Tone;
use crate::tokens::{size, text as type_size};

pub fn status_badge<'a, M: 'a>(tone: Tone, label: impl text::IntoFragment<'a>) -> Element<'a, M> {
    status_badge_with(
        tone,
        one_line(label.into_fragment().into_owned(), badge_text),
    )
}

pub fn status_badge_with<'a, M: 'a>(
    tone: Tone,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    badge_frame(tone, badge_line(tone, content.into()))
}

pub fn status_badge_steady<'a, M: 'a>(
    tone: Tone,
    content: impl Into<Element<'a, M>>,
    samples: impl IntoIterator<Item = Element<'a, M>>,
    keep_widest: bool,
) -> Element<'a, M> {
    let samples = samples.into_iter().map(|sample| badge_line(tone, sample));
    let slot = steady(samples, badge_line(tone, content.into()));
    let slot = if keep_widest {
        slot.keep_widest()
    } else {
        slot
    };
    badge_frame(tone, slot.into())
}

pub fn icon_badge<'a, M: 'a>(
    tone: Tone,
    glyph: Icon,
    label: impl text::IntoFragment<'a>,
) -> Element<'a, M> {
    let label = one_line(label.into_fragment().into_owned(), badge_text);
    badge_frame(
        tone,
        row![
            icon_with(glyph, 12.0, SvgClass::Tone(tone)),
            cap_centered(label, type_size::CAPTION)
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
    )
}

fn badge_line<'a, M: 'a>(tone: Tone, content: Element<'a, M>) -> Element<'a, M> {
    row![dot_shape(tone), cap_centered(content, type_size::CAPTION)]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
}

pub fn cap_centered<'a, M: 'a>(content: impl Into<Element<'a, M>>, size: f32) -> Element<'a, M> {
    let shift = 2.0 * crate::font::cap_drop() * size;
    if shift.abs() < 0.05 {
        return content.into();
    }
    let padding = if shift > 0.0 {
        Padding::ZERO.bottom(shift)
    } else {
        Padding::ZERO.top(-shift)
    };
    container(content).padding(padding).into()
}

fn badge_frame<'a, M: 'a>(tone: Tone, content: Element<'a, M>) -> Element<'a, M> {
    ToneFade::new(
        container(content)
            .padding(Padding::from([3.0, 10.0]))
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .class(ContainerClass::Badge(tone)),
        tone,
    )
    .into()
}

pub fn badge_text<'a>(content: String) -> Text<'a> {
    text(content)
        .size(type_size::CAPTION)
        .font(SEMIBOLD)
        .line_height(LineHeight::Absolute(Pixels(16.0)))
}

pub fn dot<'a, M: 'a>(tone: Tone) -> Element<'a, M> {
    ToneFade::new(dot_shape(tone), tone).into()
}

fn dot_shape<'a, M: 'a>(tone: Tone) -> Element<'a, M> {
    container(Space::new())
        .width(Length::Fixed(size::DOT))
        .height(Length::Fixed(size::DOT))
        .class(ContainerClass::Dot(tone))
        .into()
}
