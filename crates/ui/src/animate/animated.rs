mod state;

use iced_core::widget::{Tree, tree};
use iced_core::window;
use iced_core::{
    Clipboard, Event, Layout, Rectangle, Shell, Transformation, Vector, mouse, renderer, touch,
};
use iced_widget::button::Status;

use crate::sound::Cue;
use crate::style::Blend;
use crate::{Element, Renderer, Theme};
use state::State;

pub struct Animated<'a, M> {
    content: Element<'a, M>,
    enabled: bool,
    press_scale: bool,
    lift: bool,
    cue: Option<Cue>,
}

impl<'a, M> Animated<'a, M> {
    pub fn new(content: impl Into<Element<'a, M>>, enabled: bool) -> Self {
        Self {
            content: content.into(),
            enabled,
            press_scale: false,
            lift: false,
            cue: Some(Cue::Press),
        }
    }

    pub fn press_scale(mut self, press_scale: bool) -> Self {
        self.press_scale = press_scale;
        self
    }

    pub fn lift(mut self, lift: bool) -> Self {
        self.lift = lift;
        self
    }

    pub fn cue(mut self, cue: Option<Cue>) -> Self {
        self.cue = cue;
        self
    }
}

impl<M> iced_core::Widget<M, Theme, Renderer> for Animated<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.enabled))
    }

    delegate!(tree, size, layout, operate, mouse, overlay);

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
        let state = tree.state.downcast_mut::<State>();
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                state.now = Some(*now);
                if state.progress() < 1.0 {
                    shell.request_redraw();
                }
                return;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. })
                if over =>
            {
                state.held = true;
                if let Some(cue) = self.cue.filter(|_| self.enabled) {
                    crate::sound::cue(cue);
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                state.held = false;
            }
            _ => {}
        }
        let status = if !self.enabled {
            Status::Disabled
        } else if state.held && over {
            Status::Pressed
        } else if over {
            Status::Hovered
        } else {
            Status::Active
        };
        let before = state.status;
        state.set(status);
        if state.status == before {
            return;
        }
        shell.request_redraw();
        if status == Status::Hovered
            && before == Status::Active
            && let Some(position) = cursor.position()
        {
            let x = if viewport.width > 0.0 {
                ((position.x - viewport.x) / viewport.width).clamp(0.0, 1.0)
            } else {
                0.5
            };
            crate::sound::cue(Cue::Hover { x });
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
        let state = tree.state.downcast_ref::<State>();
        state.motion.set(theme.motion);
        let progress = state.progress();
        let themed = Theme {
            blend: (progress < 1.0).then_some(Blend {
                from: state.from,
                progress,
            }),
            ..*theme
        };
        let depth = state.blend(Status::Pressed, progress);
        let scale = 1.0 - (1.0 - theme.motion.press_scale()) * depth;
        let lift = if self.lift && !theme.motion.is_off() {
            -state.blend(Status::Hovered, progress).round()
        } else {
            0.0
        };
        let draw = |renderer: &mut Renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                &themed,
                style,
                layout,
                cursor,
                viewport,
            );
        };
        if lift != 0.0 {
            iced_core::Renderer::with_translation(renderer, Vector::new(0.0, lift), draw);
        } else if self.press_scale && scale < 1.0 {
            let center = layout.bounds().center();
            let transformation = Transformation::translate(center.x, center.y)
                * Transformation::scale(scale)
                * Transformation::translate(-center.x, -center.y);
            iced_core::Renderer::with_transformation(renderer, transformation, draw);
        } else {
            draw(renderer);
        }
    }
}

delegate!(@element Animated);
