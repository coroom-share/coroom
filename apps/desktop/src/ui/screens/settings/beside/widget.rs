use super::*;

impl Widget<Message, Theme, Renderer> for Beside<'_> {
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let max = limits.max();
        let [texts, control] = &mut self.children;
        let [text_tree, control_tree] = &mut tree.children[..] else {
            return layout::Node::new(Size::ZERO);
        };
        let loose = layout::Limits::new(Size::ZERO, max);
        let mut control_node = control
            .as_widget_mut()
            .layout(control_tree, renderer, &loose);
        let control_size = control_node.size();
        if fits(max.width, control_size.width, self.text_min) {
            let gap = if control_size.width < 1.0 {
                0.0
            } else {
                BESIDE_GAP
            };
            let room = Size::new((max.width - control_size.width - gap).max(0.0), max.height);
            let mut text_node = texts.as_widget_mut().layout(
                text_tree,
                renderer,
                &layout::Limits::new(Size::ZERO, room),
            );
            let text_size = text_node.size();
            let height = text_size.height.max(control_size.height);
            let centered = |inner: f32| ((height - inner) / 2.0).round();
            text_node.move_to_mut(Point::new(0.0, centered(text_size.height)));
            control_node.move_to_mut(Point::new(
                text_size.width + gap,
                centered(control_size.height),
            ));
            let width = text_size.width + gap + control_size.width;
            layout::Node::with_children(Size::new(width, height), vec![text_node, control_node])
        } else {
            let mut text_node = texts.as_widget_mut().layout(text_tree, renderer, &loose);
            let text_size = text_node.size();
            text_node.move_to_mut(Point::ORIGIN);
            control_node.move_to_mut(Point::new(0.0, text_size.height + BELOW_GAP));
            layout::Node::with_children(
                Size::new(
                    text_size.width.max(control_size.width),
                    text_size.height + BELOW_GAP + control_size.height,
                ),
                vec![text_node, control_node],
            )
        }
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
        for ((child, tree), layout) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .filter(|(_, layout)| layout.bounds().intersects(viewport))
        {
            child
                .as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .for_each(|((child, tree), layout)| {
                    child
                        .as_widget_mut()
                        .operate(tree, layout, renderer, operation);
                });
        });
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
        for ((child, tree), layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, tree), layout)| {
                child
                    .as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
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
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
