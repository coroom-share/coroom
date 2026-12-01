use std::cell::Cell;
use std::time::Duration;

use iced_core::widget::{Tree, tree};
use iced_core::{Clipboard, Event, Layout, Rectangle, Shell, Vector, mouse, renderer, window};

use crate::motion::{Instant, Motion};
use crate::sound::Cue;
use crate::{Element, Renderer, Theme};

const SHAKE: Duration = Duration::from_millis(240);
const SHAKE_CYCLES: f32 = 3.0;
pub(super) const SHAKE_DISTANCE: f32 = 4.0;

pub(super) fn shake_offset(t: f32) -> f32 {
    if !(0.0..1.0).contains(&t) {
        return 0.0;
    }
    (SHAKE_DISTANCE * (1.0 - t * t) * (std::f32::consts::TAU * SHAKE_CYCLES * t).sin()).round()
}

pub struct Shake<'a, M> {
    content: Element<'a, M>,
    error: Option<u64>,
}

impl<'a, M> Shake<'a, M> {
    pub fn new(content: impl Into<Element<'a, M>>, error: Option<u64>) -> Self {
        Self {
            content: content.into(),
            error,
        }
    }
}

#[derive(Debug)]
struct ShakeState {
    error: Option<u64>,
    since: Option<Instant>,
    now: Option<Instant>,
    motion: Cell<Motion>,
}

impl ShakeState {
    fn offset(&self) -> f32 {
        let (Some(since), Some(now)) = (self.since, self.now) else {
            return 0.0;
        };
        if self.motion.get().is_reduced() || self.motion.get().is_off() {
            return 0.0;
        }
        shake_offset(now.saturating_duration_since(since).as_secs_f32() / SHAKE.as_secs_f32())
    }

    fn is_shaking(&self) -> bool {
        match (self.since, self.now) {
            (Some(since), Some(now)) => now.saturating_duration_since(since) < SHAKE,
            _ => false,
        }
    }
}

impl<M> iced_core::Widget<M, Theme, Renderer> for Shake<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ShakeState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ShakeState {
            error: self.error,
            since: None,
            now: None,
            motion: Cell::new(Motion::FULL),
        })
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
        let state = tree.state.downcast_mut::<ShakeState>();
        if state.error != self.error {
            if self.error.is_some() {
                state.since = Some(state.now.unwrap_or_else(Instant::now));
                shell.request_redraw();
                crate::sound::cue(Cue::Error);
            }
            state.error = self.error;
        }
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.now = Some(*now);
            if state.is_shaking() {
                shell.request_redraw();
            }
        }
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
        let state = tree.state.downcast_ref::<ShakeState>();
        state.motion.set(theme.motion);
        let offset = state.offset();
        let draw = |renderer: &mut Renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        };
        if offset == 0.0 {
            draw(renderer);
        } else {
            iced_core::Renderer::with_translation(renderer, Vector::new(offset, 0.0), draw);
        }
    }
}

delegate!(@element Shake);
