use iced_core::layout::{self, Layout};
use iced_core::{
    Clipboard, Event, Point, Rectangle, Shell, Size, Transformation, mouse, overlay, renderer,
};

use super::state::State;
use crate::{Renderer, Theme};

const MENU_START_SCALE: f32 = 0.96;

const SHADOW_MARGIN: f32 = 16.0;

pub(super) struct Release<'a, Message> {
    pub(super) inner: overlay::Element<'a, Message, Theme, Renderer>,
    pub(super) state: &'a mut State,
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
        self.inner.as_overlay_mut().layout(renderer, bounds)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.state.motion.set(theme.motion);
        let opening = self.state.opening();
        let draw = |renderer: &mut Renderer| {
            self.inner
                .as_overlay()
                .draw(renderer, theme, style, layout, cursor);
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
            y: bounds.y - SHADOW_MARGIN,
            width: bounds.width + 2.0 * SHADOW_MARGIN,
            height: (bounds.height + SHADOW_MARGIN) * opening + SHADOW_MARGIN,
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
        self.inner
            .as_overlay()
            .mouse_interaction(layout, cursor, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        layout: Layout<'b>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.inner.as_overlay_mut().overlay(layout, renderer)
    }

    fn index(&self) -> f32 {
        self.inner.as_overlay().index()
    }
}
