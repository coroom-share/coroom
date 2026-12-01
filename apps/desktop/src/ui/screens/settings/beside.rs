use coroom_ui::tokens::space;
use coroom_ui::{Element, Renderer, Theme};
use iced_core::widget::{Operation, Tree};
use iced_core::{
    Clipboard, Event, Layout, Length, Point, Rectangle, Shell, Size, Vector, Widget, layout, mouse,
    overlay, renderer,
};

use crate::ui::app::Message;

mod widget;

const BESIDE_GAP: f32 = space::M;

const BELOW_GAP: f32 = space::XS;

pub(super) fn fits(width: f32, control: f32, text_min: f32) -> bool {
    control < 1.0 || width - control - BESIDE_GAP >= text_min
}

pub(super) struct Beside<'a> {
    children: [Element<'a, Message>; 2],
    text_min: f32,
}

impl<'a> Beside<'a> {
    pub(super) fn new(
        texts: impl Into<Element<'a, Message>>,
        control: Element<'a, Message>,
        text_min: f32,
    ) -> Self {
        Self {
            children: [texts.into(), control],
            text_min,
        }
    }
}

impl<'a> From<Beside<'a>> for Element<'a, Message> {
    fn from(beside: Beside<'a>) -> Self {
        Element::new(beside)
    }
}
