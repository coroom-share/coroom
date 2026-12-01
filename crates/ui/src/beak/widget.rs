use iced_core::layout::{self, Layout};
use iced_core::widget::tree::Tree;
use iced_core::{
    Background, Clipboard, Event, Length, Point, Rectangle, Shell, Size, Vector, Widget, mouse,
    overlay, renderer,
};
use iced_widget::container;

use super::{Beak, draw, tip_x};
use crate::style::ContainerClass;
use crate::tokens::beak::{HALF_WIDTH, HEIGHT};
use crate::{Element, Renderer, Theme};

pub struct WithBeak<'a, Message> {
    panel: Element<'a, Message>,
    class: ContainerClass,
    from_right: f32,
}

pub fn with_beak<'a, Message>(
    panel: impl Into<Element<'a, Message>>,
    class: ContainerClass,
    from_right: f32,
) -> WithBeak<'a, Message> {
    WithBeak {
        panel: panel.into(),
        class,
        from_right,
    }
}

impl<'a, Message: 'a> From<WithBeak<'a, Message>> for Element<'a, Message> {
    fn from(widget: WithBeak<'a, Message>) -> Self {
        Element::new(widget)
    }
}

impl<Message> Widget<Message, Theme, Renderer> for WithBeak<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.panel)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.panel));
    }

    fn size(&self) -> Size<Length> {
        self.panel.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.shrink(Size::new(0.0, HEIGHT));
        let panel = self
            .panel
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &limits)
            .move_to(Point::new(0.0, HEIGHT));
        let size = panel.size();
        layout::Node::with_children(Size::new(size.width, size.height + HEIGHT), vec![panel])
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
        let Some(panel) = layout.children().next() else {
            return;
        };
        self.panel.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            panel,
            cursor,
            viewport,
        );
        let look = <Theme as container::Catalog>::style(theme, &self.class);
        let fill = match look.background {
            Some(Background::Color(color)) => color,
            _ => return,
        };
        let bounds = panel.bounds();
        let corner = look.border.radius.top_right;
        let x = tip_x(bounds.x + bounds.width - self.from_right, bounds, corner);
        let beak = Beak {
            tip: Point::new(x, bounds.y - HEIGHT),
            base: bounds.y,
            half_width: HALF_WIDTH,
        };
        draw(renderer, beak, fill, look.border.color, look.border.width);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced_core::widget::Operation,
    ) {
        if let Some(panel) = layout.children().next() {
            self.panel
                .as_widget_mut()
                .operate(&mut tree.children[0], panel, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(panel) = layout.children().next() {
            self.panel.as_widget_mut().update(
                &mut tree.children[0],
                event,
                panel,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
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
        layout
            .children()
            .next()
            .map(|panel| {
                self.panel.as_widget().mouse_interaction(
                    &tree.children[0],
                    panel,
                    cursor,
                    viewport,
                    renderer,
                )
            })
            .unwrap_or_default()
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let panel = layout.children().next()?;
        self.panel.as_widget_mut().overlay(
            &mut tree.children[0],
            panel,
            renderer,
            viewport,
            translation,
        )
    }
}
