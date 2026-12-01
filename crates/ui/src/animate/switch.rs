mod state;

use std::cell::Cell;

use iced_core::widget::{Tree, tree};
use iced_core::{
    Background, Border, Clipboard, Color, Event, Layout, Length, Rectangle, Shell, Size, border,
    layout, mouse, renderer, touch, window,
};

use crate::motion::{Instant, Motion, Token};
use crate::sound::Cue;
use crate::style::mix;
use crate::{Renderer, Theme};
use state::SwitchState;

type OnToggle<'a, M> = Box<dyn Fn(bool) -> M + 'a>;

pub struct Switch<'a, M> {
    value: bool,
    on_toggle: Option<OnToggle<'a, M>>,
    size: f32,
}

impl<'a, M> Switch<'a, M> {
    pub fn new(value: bool, on_toggle: Option<impl Fn(bool) -> M + 'a>, size: f32) -> Self {
        Self {
            value,
            on_toggle: on_toggle.map(|f| Box::new(f) as OnToggle<'a, M>),
            size,
        }
    }
}

impl<M> iced_core::Widget<M, Theme, Renderer> for Switch<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SwitchState>()
    }

    fn state(&self) -> tree::State {
        let motion = Motion::FULL;
        tree::State::new(SwitchState {
            spring: motion.spring(Token::Panel, f32::from(u8::from(self.value))),
            now: None,
            hovered: false,
            motion: Cell::new(motion),
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size * 2.0), Length::Fixed(self.size))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(
            Length::Fixed(self.size * 2.0),
            Length::Fixed(self.size),
            Size::ZERO,
        ))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<SwitchState>();
        let target = f32::from(u8::from(self.value));
        let now = state.now.unwrap_or_else(Instant::now);
        state
            .spring
            .set_settle(state.motion.get().spring_settle(Token::Panel));
        if state.spring.target() != target {
            state.spring.go(target, now);
            shell.request_redraw();
        }
        let over = cursor.is_over(layout.bounds());
        if over != state.hovered {
            state.hovered = over;
            shell.request_redraw();
        }
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                state.now = Some(*now);
                if state.spring.is_animating(*now) {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. })
                if over =>
            {
                if let Some(on_toggle) = &self.on_toggle {
                    shell.publish(on_toggle(!self.value));
                    shell.capture_event();
                    crate::sound::cue(Cue::Toggle(!self.value));
                }
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        use iced_core::Renderer as _;
        use iced_widget::toggler::{Catalog as _, Status};

        let state = tree.state.downcast_ref::<SwitchState>();
        state.motion.set(theme.motion);
        let position = state.position();
        let status = |is_toggled| {
            if self.on_toggle.is_none() {
                Status::Disabled { is_toggled }
            } else if state.hovered {
                Status::Hovered { is_toggled }
            } else {
                Status::Active { is_toggled }
            }
        };
        let off = theme.style(&(), status(false));
        let on = theme.style(&(), status(true));
        let color = |background: Background| match background {
            Background::Color(color) => color,
            Background::Gradient(_) => Color::TRANSPARENT,
        };
        let bounds = layout.bounds();
        let mix_width = |off: f32, on: f32| off + (on - off) * position.clamp(0.0, 1.0);
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    color: mix(
                        off.background_border_color,
                        on.background_border_color,
                        position,
                    ),
                    width: mix_width(off.background_border_width, on.background_border_width),
                    radius: border::radius(bounds.height / 2.0),
                },
                ..renderer::Quad::default()
            },
            mix(color(off.background), color(on.background), position),
        );
        let padding = (bounds.height * on.padding_ratio).round();
        let side = bounds.height - 2.0 * padding;
        let travel = bounds.width - 2.0 * padding - side;
        let extra = side * state.stretch();
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: bounds.x + padding + (travel - extra) * position,
                    y: bounds.y + padding,
                    width: side + extra,
                    height: side,
                },
                border: border::rounded(side / 2.0),
                ..renderer::Quad::default()
            },
            mix(color(off.foreground), color(on.foreground), position),
        );
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.on_toggle.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
}

delegate!(@element Switch);
