use iced_core::Pixels;
use iced_widget::text;

use crate::font::{MONO, SEMIBOLD, UI};
use crate::style::TextClass;
use crate::tokens::text as type_size;
use crate::{Renderer, Theme};

pub type Text<'a> = iced_widget::Text<'a, Theme, Renderer>;

pub fn title<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content).size(type_size::TITLE).font(SEMIBOLD)
}

pub fn heading<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content).size(type_size::HEADING).font(SEMIBOLD)
}

pub fn body<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content).size(type_size::BODY).font(UI)
}

pub fn strong<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content).size(type_size::BODY).font(SEMIBOLD)
}

pub fn secondary<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content)
        .size(type_size::SECONDARY)
        .font(UI)
        .class(TextClass::Secondary)
}

pub fn caption<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content)
        .size(type_size::CAPTION)
        .font(UI)
        .class(TextClass::Secondary)
}

pub fn mono<'a>(content: impl text::IntoFragment<'a>, size: f32) -> Text<'a> {
    text(content).size(size).font(MONO)
}

pub fn px(value: f32) -> Pixels {
    Pixels(value)
}
