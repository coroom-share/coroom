use iced_core::widget::operation::Operation;
use iced_core::widget::{Tree, tree};
use iced_core::{
    Clipboard, Event, Layout, Length, Rectangle, Shell, Size, Vector, layout, mouse, overlay,
    renderer,
};

use super::Anchored;
use super::anchor::{Move, Probe, State, find, pick_anchor};
use crate::{Renderer, Theme};

impl<M> iced_core::Widget<M, Theme, Renderer> for Anchored<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content_tree = &mut tree.children[0];
        let node = self
            .content
            .as_widget_mut()
            .layout(content_tree, renderer, limits);
        let layout = Layout::new(&node);
        let mut probe = Probe::default();
        self.content
            .as_widget_mut()
            .operate(content_tree, layout, renderer, &mut probe);
        let (Some(scroll), Some(content)) = (probe.0, layout.children().next()) else {
            return node;
        };
        let state = tree.state.downcast_mut::<State>();
        let max = (scroll.content_bounds.height - scroll.bounds.height).max(0.0);
        let mut offset = scroll.offset;
        let mut moved = None;
        if state.key != Some(self.key) {
            if let Some(old) = state.key {
                state.offsets.insert(old, state.offset);
            }
            offset = state
                .offsets
                .get(&self.key)
                .copied()
                .unwrap_or(0.0)
                .min(max);
            moved = Some(Move::To(offset));
            state.key = Some(self.key);
        } else if offset > 0.0
            && let Some(anchor) = &state.anchor
            && let Some(y) = find(content, &anchor.path)
            && (y - anchor.y).abs() >= 0.5
        {
            let target = (offset + y - anchor.y).clamp(0.0, max);
            moved = Some(Move::By(target - offset));
            offset = target;
        }
        state.offset = offset;
        state.anchor = pick_anchor(content, offset);
        if let Some(mut moved) = moved {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                layout,
                renderer,
                &mut moved,
            );
        }
        node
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
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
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
            cursor,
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
            translation,
        )
    }
}
