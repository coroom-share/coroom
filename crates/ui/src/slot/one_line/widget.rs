use iced_core::widget::{Tree, tree};
use iced_core::{
    Clipboard, Event, Layout, Length, Rectangle, Shell, Size, Vector, layout, mouse, overlay,
    renderer,
};

use super::{Cut, OneLine};
use crate::widget::with_tooltip;
use crate::{Element, Renderer, Theme};

impl<'a, M: 'a> iced_core::Widget<M, Theme, Renderer> for OneLine<'a, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Cut>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Cut::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::empty()]
    }

    fn diff(&self, _tree: &mut Tree) {}

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(self.width).height(Length::Shrink);
        let max = limits.max();
        let key = (self.full.clone(), max.width.to_bits());
        let cut = tree.state.downcast_mut::<Cut>();
        if cut.key.as_ref() != Some(&key) {
            let shown = self.cut(max.width, renderer, max.height);
            let cut = tree.state.downcast_mut::<Cut>();
            cut.shown = shown;
            cut.key = Some(key);
        }
        let shown = tree.state.downcast_ref::<Cut>().shown.clone();
        let mut inner: Element<'a, M> = match shown {
            Some(shown) => with_tooltip(self.text(shown), self.full.clone()),
            None => self.text(self.full.clone()).into(),
        };
        if tree.children.is_empty() {
            tree.children.push(Tree::empty());
        }
        tree.children[0].diff(inner.as_widget());
        let node = inner
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &limits);
        self.inner = Some(inner);
        let size = limits.resolve(self.width, Length::Shrink, node.size());
        layout::Node::with_children(size, vec![node])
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
        if let (Some(inner), Some(shown)) = (&self.inner, layout.children().next()) {
            inner.as_widget().draw(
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
        operation: &mut dyn iced_core::widget::Operation,
    ) {
        if let (Some(inner), Some(shown)) = (&mut self.inner, layout.children().next()) {
            inner
                .as_widget_mut()
                .operate(&mut tree.children[0], shown, renderer, operation);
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
        if let (Some(inner), Some(shown)) = (&mut self.inner, layout.children().next()) {
            inner.as_widget_mut().update(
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
        match (&self.inner, layout.children().next()) {
            (Some(inner), Some(shown)) => inner.as_widget().mouse_interaction(
                &tree.children[0],
                shown,
                cursor,
                viewport,
                renderer,
            ),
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
        let shown = layout.children().next()?;
        self.inner.as_mut()?.as_widget_mut().overlay(
            &mut tree.children[0],
            shown,
            renderer,
            viewport,
            translation,
        )
    }
}
