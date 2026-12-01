use iced_core::widget::Tree;
use iced_core::{
    Clipboard, Event, Layout, Point, Rectangle, Shell, Vector, mouse, overlay, renderer,
};

use crate::{Element, Renderer, Theme};

pub struct Shift<'a, M> {
    content: Element<'a, M>,
    offset: Vector,
}

impl<'a, M> Shift<'a, M> {
    pub fn new(content: impl Into<Element<'a, M>>, offset: Vector) -> Self {
        Self {
            content: content.into(),
            offset,
        }
    }
}

fn shifted(cursor: mouse::Cursor, offset: Vector) -> mouse::Cursor {
    let shift = |point: Point| Point::new(point.x - offset.x, point.y - offset.y);
    match cursor {
        mouse::Cursor::Available(point) => mouse::Cursor::Available(shift(point)),
        mouse::Cursor::Levitating(point) => mouse::Cursor::Levitating(shift(point)),
        mouse::Cursor::Unavailable => mouse::Cursor::Unavailable,
    }
}

impl<M> iced_core::Widget<M, Theme, Renderer> for Shift<'_, M> {
    delegate!(tree, size, layout, operate);

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            shifted(cursor, self.offset),
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let cursor = shifted(cursor, self.offset);
        let draw = |renderer: &mut Renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        };
        if self.offset == Vector::ZERO {
            draw(renderer);
        } else {
            iced_core::Renderer::with_translation(renderer, self.offset, draw);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            shifted(cursor, self.offset),
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation + self.offset,
        )
    }
}

delegate!(@element Shift);
