use std::ops::Range;

use iced_core::text::{LineHeight, Wrapping};
use iced_core::{Color, Font, Length, Pixels};

use crate::style::TextClass;

mod draw;
mod events;
mod state;
mod text;
mod widget;

#[cfg(test)]
mod tests;

pub struct Selectable<'a, Message> {
    content: &'a str,
    links: Vec<(Range<usize>, String)>,
    size: Option<Pixels>,
    font: Option<Font>,
    line_height: LineHeight,
    wrapping: Wrapping,
    width: Length,
    class: TextClass,
    link_color: Option<Color>,
    selection: Option<Color>,
    on_link: Option<Box<dyn Fn(String) -> Message + 'a>>,
    on_copy: Option<Box<dyn Fn(String) -> Message + 'a>>,
}

pub fn selectable<'a, Message>(content: &'a str) -> Selectable<'a, Message> {
    Selectable {
        content,
        links: Vec::new(),
        size: None,
        font: None,
        line_height: LineHeight::default(),
        wrapping: Wrapping::WordOrGlyph,
        width: Length::Fill,
        class: TextClass::Inherit,
        link_color: None,
        selection: None,
        on_link: None,
        on_copy: None,
    }
}

impl<'a, Message> Selectable<'a, Message> {
    #[must_use]
    pub fn links(mut self, links: impl IntoIterator<Item = (Range<usize>, String)>) -> Self {
        self.links = links
            .into_iter()
            .filter(|(range, _)| {
                range.start < range.end
                    && self.content.is_char_boundary(range.start)
                    && self.content.is_char_boundary(range.end)
                    && range.end <= self.content.len()
            })
            .collect();
        self.links.sort_by_key(|(range, _)| range.start);
        self
    }

    #[must_use]
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = Some(size.into());
        self
    }

    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.font = Some(font);
        self
    }

    #[must_use]
    pub fn wrapping(mut self, wrapping: Wrapping) -> Self {
        self.wrapping = wrapping;
        self
    }

    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    #[must_use]
    pub fn class(mut self, class: TextClass) -> Self {
        self.class = class;
        self
    }

    #[must_use]
    pub fn link_color(mut self, color: Color) -> Self {
        self.link_color = Some(color);
        self
    }

    #[must_use]
    pub fn selection(mut self, color: Color) -> Self {
        self.selection = Some(color);
        self
    }

    #[must_use]
    pub fn on_link(mut self, on_link: impl Fn(String) -> Message + 'a) -> Self {
        self.on_link = Some(Box::new(on_link));
        self
    }

    #[must_use]
    pub fn on_copy(mut self, on_copy: impl Fn(String) -> Message + 'a) -> Self {
        self.on_copy = Some(Box::new(on_copy));
        self
    }
}
