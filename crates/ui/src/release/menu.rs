use iced_core::layout::{self, Layout};
use iced_core::{
    Background, Clipboard, Event, Point, Rectangle, Shell, Size, Transformation, mouse, overlay,
    renderer,
};

use iced_widget::overlay::menu;

use super::state::State;
use crate::tokens::beak;
use crate::{Renderer, Theme};

const MENU_START_SCALE: f32 = 0.96;

const SHADOW_MARGIN: f32 = 16.0;

pub(super) struct Release<'a, Message> {
    pub(super) inner: overlay::Element<'a, Message, Theme, Renderer>,
    pub(super) state: &'a mut State,
    pub(super) anchor: Rectangle,
}

fn panel(layout: Layout<'_>) -> Layout<'_> {
    layout.children().next().unwrap_or(layout)
}

impl<Message> Release<'_, Message> {
    fn over_option(&self, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer) -> bool {
        cursor.is_over(layout.bounds())
            && self
                .inner
                .as_overlay()
                .mouse_interaction(layout, cursor, renderer)
                == mouse::Interaction::Pointer
    }

    fn forward(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        self.inner
            .as_overlay_mut()
            .update(event, layout, cursor, renderer, clipboard, shell);
    }
}

impl<Message> overlay::Overlay<Message, Theme, Renderer> for Release<'_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let room = Size::new(bounds.width, (bounds.height - beak::HEIGHT).max(0.0));
        let node = self.inner.as_overlay_mut().layout(renderer, room);
        let shift = crate::beak::offset(self.anchor, node.bounds());
        let panel = node.bounds() + shift;
        let frame = panel.union(&crate::beak::place(self.anchor, panel, 0.0).bounds());
        let inside = node.move_to(Point::ORIGIN + (panel.position() - frame.position()));
        layout::Node::with_children(frame.size(), vec![inside]).move_to(frame.position())
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let layout = panel(layout);
        self.state.motion.set(theme.motion);
        let opening = self.state.opening();
        let draw = |renderer: &mut Renderer| {
            self.inner
                .as_overlay()
                .draw(renderer, theme, style, layout, cursor);
            let look = <Theme as menu::Catalog>::style(theme, &());
            let Background::Color(fill) = look.background else {
                return;
            };
            crate::beak::draw(
                renderer,
                crate::beak::place(self.anchor, layout.bounds(), look.border.radius.top_left),
                fill,
                look.border.color,
                look.border.width,
            );
        };
        if opening >= 1.0 {
            draw(renderer);
            return;
        }
        let bounds = layout.bounds();
        let scale = MENU_START_SCALE + (1.0 - MENU_START_SCALE) * opening;
        let origin = Point::new(bounds.center_x(), bounds.y);
        let transformation = Transformation::translate(origin.x, origin.y)
            * Transformation::scale(scale)
            * Transformation::translate(-origin.x, -origin.y);
        let clip = Rectangle {
            x: bounds.x - SHADOW_MARGIN,
            y: bounds.y - SHADOW_MARGIN - beak::HEIGHT,
            width: bounds.width + 2.0 * SHADOW_MARGIN,
            height: (bounds.height + SHADOW_MARGIN + beak::HEIGHT) * opening + SHADOW_MARGIN,
        };
        iced_core::Renderer::with_layer(renderer, clip, |renderer| {
            iced_core::Renderer::with_transformation(renderer, transformation, draw);
        });
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced_core::widget::Operation,
    ) {
        let layout = panel(layout);
        self.inner
            .as_overlay_mut()
            .operate(layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let layout = panel(layout);
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Window(iced_core::window::Event::RedrawRequested(now)) => {
                self.state.now = Some(*now);
                if self.state.opening() < 1.0 {
                    shell.request_redraw();
                }
                self.forward(event, layout, cursor, renderer, clipboard, shell);
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                if self.over_option(layout, cursor, renderer) {
                    self.state.armed = true;
                } else {
                    self.forward(event, layout, cursor, renderer, clipboard, shell);
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if std::mem::take(&mut self.state.armed)
                    && self.over_option(layout, cursor, renderer)
                {
                    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
                    self.forward(&press, layout, cursor, renderer, clipboard, shell);
                    shell.capture_event();
                }
                self.forward(event, layout, cursor, renderer, clipboard, shell);
            }
            _ => self.forward(event, layout, cursor, renderer, clipboard, shell),
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let layout = panel(layout);
        self.inner
            .as_overlay()
            .mouse_interaction(layout, cursor, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        layout: Layout<'b>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let layout = panel(layout);
        self.inner.as_overlay_mut().overlay(layout, renderer)
    }

    fn index(&self) -> f32 {
        self.inner.as_overlay().index()
    }
}
