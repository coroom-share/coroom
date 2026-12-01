use super::*;

pub(crate) struct Night<'a> {
    content: Element<'a, Message>,
    palette: Palette,
}

impl<'a> Night<'a> {
    pub(crate) fn over(
        content: impl Into<Element<'a, Message>>,
        palette: Option<Palette>,
    ) -> Element<'a, Message> {
        let content = content.into();
        match palette {
            Some(palette) => Night { content, palette }.into(),
            None => content,
        }
    }
}

impl iced_core::Widget<Message, Theme, coroom_ui::Renderer> for Night<'_> {
    fn tag(&self) -> iced_core::widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> iced_core::widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<iced_core::widget::Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut iced_core::widget::Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> iced_core::Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut iced_core::widget::Tree,
        renderer: &coroom_ui::Renderer,
        limits: &iced_core::layout::Limits,
    ) -> iced_core::layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut iced_core::widget::Tree,
        layout: iced_core::Layout<'_>,
        renderer: &coroom_ui::Renderer,
        operation: &mut dyn iced_core::widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut iced_core::widget::Tree,
        event: &iced_core::Event,
        layout: iced_core::Layout<'_>,
        cursor: iced_core::mouse::Cursor,
        renderer: &coroom_ui::Renderer,
        clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut iced_core::Shell<'_, Message>,
        viewport: &iced_core::Rectangle,
    ) {
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &iced_core::widget::Tree,
        layout: iced_core::Layout<'_>,
        cursor: iced_core::mouse::Cursor,
        viewport: &iced_core::Rectangle,
        renderer: &coroom_ui::Renderer,
    ) -> iced_core::mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &iced_core::widget::Tree,
        renderer: &mut coroom_ui::Renderer,
        theme: &Theme,
        _style: &iced_core::renderer::Style,
        layout: iced_core::Layout<'_>,
        cursor: iced_core::mouse::Cursor,
        viewport: &iced_core::Rectangle,
    ) {
        let night = Theme {
            palette: self.palette,
            ..*theme
        };
        let style = iced_core::renderer::Style {
            text_color: night.text_color(),
        };
        self.content
            .as_widget()
            .draw(tree, renderer, &night, &style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced_core::widget::Tree,
        layout: iced_core::Layout<'b>,
        renderer: &coroom_ui::Renderer,
        viewport: &iced_core::Rectangle,
        translation: iced_core::Vector,
    ) -> Option<iced_core::overlay::Element<'b, Message, Theme, coroom_ui::Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

impl<'a> From<Night<'a>> for Element<'a, Message> {
    fn from(night: Night<'a>) -> Self {
        Element::new(night)
    }
}

pub(crate) const BRAND_ICON: f32 = 22.0;

pub(crate) const RAIL_ICON: f32 = 20.0;

pub(crate) const RAIL_AVATAR: f32 = 24.0;

pub(crate) const LIVE_MARK: f32 = 14.0;
