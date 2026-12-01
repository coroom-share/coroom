macro_rules! delegate {
    ($($part:ident),+) => {
        $(delegate!(@$part);)+
    };
    (@tree) => {
        fn children(&self) -> Vec<::iced_core::widget::Tree> {
            vec![::iced_core::widget::Tree::new(&self.content)]
        }

        fn diff(&self, tree: &mut ::iced_core::widget::Tree) {
            tree.diff_children(std::slice::from_ref(&self.content));
        }
    };
    (@size) => {
        fn size(&self) -> ::iced_core::Size<::iced_core::Length> {
            self.content.as_widget().size()
        }

        fn size_hint(&self) -> ::iced_core::Size<::iced_core::Length> {
            self.content.as_widget().size_hint()
        }
    };
    (@layout) => {
        fn layout(
            &mut self,
            tree: &mut ::iced_core::widget::Tree,
            renderer: &crate::Renderer,
            limits: &::iced_core::layout::Limits,
        ) -> ::iced_core::layout::Node {
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits)
        }
    };
    (@operate) => {
        fn operate(
            &mut self,
            tree: &mut ::iced_core::widget::Tree,
            layout: ::iced_core::Layout<'_>,
            renderer: &crate::Renderer,
            operation: &mut dyn ::iced_core::widget::operation::Operation,
        ) {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
        }
    };
    (@mouse) => {
        fn mouse_interaction(
            &self,
            tree: &::iced_core::widget::Tree,
            layout: ::iced_core::Layout<'_>,
            cursor: ::iced_core::mouse::Cursor,
            viewport: &::iced_core::Rectangle,
            renderer: &crate::Renderer,
        ) -> ::iced_core::mouse::Interaction {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                layout,
                cursor,
                viewport,
                renderer,
            )
        }
    };
    (@overlay) => {
        fn overlay<'b>(
            &'b mut self,
            tree: &'b mut ::iced_core::widget::Tree,
            layout: ::iced_core::Layout<'b>,
            renderer: &crate::Renderer,
            viewport: &::iced_core::Rectangle,
            translation: ::iced_core::Vector,
        ) -> Option<::iced_core::overlay::Element<'b, M, crate::Theme, crate::Renderer>> {
            self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                layout,
                renderer,
                viewport,
                translation,
            )
        }
    };
    (@element $widget:ident) => {
        impl<'a, M: 'a> From<$widget<'a, M>> for crate::Element<'a, M> {
            fn from(widget: $widget<'a, M>) -> Self {
                crate::Element::new(widget)
            }
        }
    };
}
