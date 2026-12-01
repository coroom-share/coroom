use iced_core::widget::Tree;
use iced_core::widget::operation::Operation;
use iced_core::{
    Clipboard, Event, Layout, Length, Rectangle, Shell, Size, Vector, layout, mouse, overlay,
    renderer,
};

use crate::{Element, Renderer, Theme};

pub struct Collapse<'a, M> {
    content: Element<'a, M>,
    factor: f32,
}

impl<'a, M> Collapse<'a, M> {
    pub fn new(content: impl Into<Element<'a, M>>, factor: f32) -> Self {
        Self {
            content: content.into(),
            factor: factor.clamp(0.0, 1.0),
        }
    }
}

impl<M> iced_core::Widget<M, Theme, Renderer> for Collapse<'_, M> {
    delegate!(tree);

    fn size(&self) -> Size<Length> {
        let size = self.content.as_widget().size();
        Size::new(size.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &limits.loose());
        let size = child.size();
        let height = if self.factor >= 1.0 {
            size.height
        } else {
            (size.height * self.factor).round()
        };
        layout::Node::with_children(
            limits.resolve(
                Length::Shrink,
                Length::Shrink,
                Size::new(size.width, height),
            ),
            vec![child],
        )
    }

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
        let Some(child) = layout.children().next() else {
            return;
        };
        let cursor = if cursor.is_over(layout.bounds()) {
            cursor
        } else {
            cursor.levitate()
        };
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            child,
            cursor,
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
        let (Some(child), Some(clip)) = (
            layout.children().next(),
            layout.bounds().intersection(viewport),
        ) else {
            return;
        };
        if self.factor <= 0.0 {
            return;
        }
        let draw = |renderer: &mut Renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child,
                cursor,
                &clip,
            );
        };
        if self.factor >= 1.0 {
            draw(renderer);
        } else {
            iced_core::Renderer::with_layer(renderer, clip, draw);
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(child) = layout.children().next() {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], child, renderer, operation);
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
        match layout.children().next() {
            Some(child) if cursor.is_over(layout.bounds()) => self
                .content
                .as_widget()
                .mouse_interaction(&tree.children[0], child, cursor, viewport, renderer),
            _ => mouse::Interaction::None,
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        if self.factor <= 0.0 {
            return None;
        }
        let child = layout.children().next()?;
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            child,
            renderer,
            viewport,
            translation,
        )
    }
}

delegate!(@element Collapse);
