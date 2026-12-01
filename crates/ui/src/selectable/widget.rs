use iced_core::layout::{self, Layout};
use iced_core::mouse;
use iced_core::text::Renderer as _;
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Clipboard, Element, Event, Length, Point, Rectangle, Shell, Size, Widget, renderer,
};

use super::Selectable;
use super::state::{Shape, State};
use crate::{Renderer, Theme};

impl<Message> Widget<Message, Theme, Renderer> for Selectable<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        layout::sized(limits, self.width, Length::Shrink, |limits| {
            let shape = Shape {
                width: limits.max().width,
                size: self.size.unwrap_or_else(|| renderer.default_size()),
                font: self.font.unwrap_or_else(|| renderer.default_font()),
                line_height: self.line_height,
                wrapping: self.wrapping,
                link_color: self.link_color,
            };
            if state.content != self.content || state.links != self.links {
                self.content.clone_into(&mut state.content);
                state.links.clone_from(&self.links);
                state.anchor = 0;
                state.head = 0;
                state.dragging = false;
                state.pressed_link = None;
                state.hovered_link = None;
                state.rebuild(shape);
            } else {
                match state.shape {
                    Some(old) if old == shape => {}
                    Some(old)
                        if Shape {
                            width: shape.width,
                            ..old
                        } == shape =>
                    {
                        state.resize(shape)
                    }
                    _ => state.rebuild(shape),
                }
            }
            state.size()
        })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.intersects(viewport) {
            let state = tree.state.downcast_ref::<State>();
            self.paint(state, renderer, theme, defaults, bounds, viewport);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        self.handle(state, event, layout.bounds(), cursor, shell);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        if state.dragging {
            mouse::Interaction::Text
        } else if state.hovered_link.is_some() && self.on_link.is_some() {
            mouse::Interaction::Pointer
        } else if cursor
            .position_over(layout.bounds())
            .is_some_and(|point| state.over_text(Point::ORIGIN + (point - layout.position())))
        {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, Message: 'a> From<Selectable<'a, Message>> for Element<'a, Message, Theme, Renderer> {
    fn from(widget: Selectable<'a, Message>) -> Self {
        Element::new(widget)
    }
}
