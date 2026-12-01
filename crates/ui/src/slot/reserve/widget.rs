use iced_core::widget::operation::Operation;
use iced_core::widget::{Tree, tree};
use iced_core::{
    Clipboard, Event, Layout, Length, Rectangle, Shell, Size, Vector, layout, mouse, overlay,
    renderer,
};

use super::{Reserve, Widest};
use crate::{Renderer, Theme};

impl<M> iced_core::Widget<M, Theme, Renderer> for Reserve<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Widest>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Widest::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let loose = limits.loose();
        let mut nodes: Vec<layout::Node> = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(child, tree)| child.as_widget_mut().layout(tree, renderer, &loose))
            .collect();
        let mut intrinsic = nodes
            .iter()
            .fold(Size::ZERO, |size, node| size.max(node.size()));
        if self.keep_widest {
            let widest = tree.state.downcast_mut::<Widest>();
            intrinsic = intrinsic.max(widest.0);
            widest.0 = intrinsic;
        }
        if let Some((widest, key)) = &self.shared {
            intrinsic = widest.widen(key, intrinsic);
        }
        let size = limits.resolve(Length::Shrink, Length::Shrink, intrinsic);
        nodes[0].align_mut(self.align_x, self.align_y, size);
        layout::Node::with_children(size, nodes)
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
        if let Some(shown) = layout.children().next() {
            self.children[0].as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                shown,
                cursor,
                viewport,
            );
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(shown) = layout.children().next() {
            self.children[0].as_widget_mut().operate(
                &mut tree.children[0],
                shown,
                renderer,
                operation,
            );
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
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Some(shown) = layout.children().next() {
            self.children[0].as_widget_mut().update(
                &mut tree.children[0],
                event,
                shown,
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
            .map_or(mouse::Interaction::None, |shown| {
                self.children[0].as_widget().mouse_interaction(
                    &tree.children[0],
                    shown,
                    cursor,
                    viewport,
                    renderer,
                )
            })
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let shown = layout.children().next()?;
        self.children[0].as_widget_mut().overlay(
            &mut tree.children[0],
            shown,
            renderer,
            viewport,
            translation,
        )
    }
}
