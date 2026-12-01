use std::cell::Cell;
use std::time::Duration;

use iced_core::widget::{Tree, tree};
use iced_core::{Clipboard, Event, Layout, Rectangle, Shell, layout, mouse, renderer, window};

use crate::motion::{Instant, Motion, Token};
use crate::{Element, Renderer, Theme};

const COUNT: Duration = Duration::from_millis(300);

type Build<'a, M> = Box<dyn Fn(f64) -> Element<'a, M> + 'a>;

pub struct Count<'a, M> {
    value: f64,
    build: Build<'a, M>,
    content: Element<'a, M>,
    built: f64,
}

impl<'a, M> Count<'a, M> {
    pub fn new(value: f64, build: impl Fn(f64) -> Element<'a, M> + 'a) -> Self {
        let content = build(value);
        Self {
            value,
            build: Box::new(build),
            content,
            built: value,
        }
    }
}

#[derive(Debug)]
pub(super) struct CountState {
    pub(super) from: f64,
    pub(super) to: f64,
    pub(super) since: Option<Instant>,
    pub(super) now: Option<Instant>,
    pub(super) motion: Cell<Motion>,
}

impl CountState {
    fn progress(&self) -> f32 {
        let (Some(since), Some(now)) = (self.since, self.now) else {
            return 1.0;
        };
        let motion = self.motion.get();
        let duration = motion.scale(COUNT);
        if motion.is_reduced() || motion.is_off() || duration.is_zero() {
            return 1.0;
        }
        let t = now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32();
        if t >= 1.0 {
            1.0
        } else {
            Token::Panel.easing().value(t.max(0.0))
        }
    }

    pub(super) fn shown(&self) -> f64 {
        self.from + (self.to - self.from) * f64::from(self.progress())
    }
}

impl<M> iced_core::Widget<M, Theme, Renderer> for Count<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<CountState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(CountState {
            from: self.value,
            to: self.value,
            since: None,
            now: None,
            motion: Cell::new(Motion::FULL),
        })
    }

    delegate!(tree, size, operate, mouse);

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<CountState>();
        if state.to != self.value {
            state.from = state.shown();
            state.to = self.value;
            state.since = state.now;
        }
        let shown = state.shown();
        if shown != self.built {
            self.content = (self.build)(shown);
            self.built = shown;
            tree.children[0].diff(&self.content);
        }
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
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
        let state = tree.state.downcast_mut::<CountState>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.now = Some(*now);
            if state.to != self.value || state.since.is_some() && state.progress() < 1.0 {
                shell.invalidate_layout();
                shell.request_redraw();
            } else if state.since.is_some() {
                state.since = None;
                shell.invalidate_layout();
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
        tree.state
            .downcast_ref::<CountState>()
            .motion
            .set(theme.motion);
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}

delegate!(@element Count);
