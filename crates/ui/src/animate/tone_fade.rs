use std::cell::Cell;

use iced_core::widget::{Tree, tree};
use iced_core::{Clipboard, Event, Layout, Rectangle, Shell, mouse, renderer, window};

use crate::motion::{Instant, Motion, Token};
use crate::style::Fade;
use crate::theme::Tone;
use crate::{Element, Renderer, Theme};

pub struct ToneFade<'a, M> {
    content: Element<'a, M>,
    tone: Tone,
}

impl<'a, M> ToneFade<'a, M> {
    pub fn new(content: impl Into<Element<'a, M>>, tone: Tone) -> Self {
        Self {
            content: content.into(),
            tone,
        }
    }
}

#[derive(Debug)]
struct ToneFadeState {
    tone: Tone,
    from: Tone,
    since: Option<Instant>,
    now: Option<Instant>,
    motion: Cell<Motion>,
}

impl ToneFadeState {
    fn progress(&self) -> f32 {
        let (Some(since), Some(now)) = (self.since, self.now) else {
            return 1.0;
        };
        let duration = self.motion.get().duration(Token::Panel);
        if duration.is_zero() {
            return 1.0;
        }
        let t = now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32();
        if t >= 1.0 {
            1.0
        } else {
            Token::Panel.easing().value(t.max(0.0))
        }
    }
}

impl<M> iced_core::Widget<M, Theme, Renderer> for ToneFade<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ToneFadeState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ToneFadeState {
            tone: self.tone,
            from: self.tone,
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
        let state = tree.state.downcast_mut::<ToneFadeState>();
        if state.tone != self.tone {
            if state.progress() >= 0.5 {
                state.from = state.tone;
            }
            state.tone = self.tone;
            state.since = Some(state.now.unwrap_or_else(Instant::now));
            shell.request_redraw();
        }
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.now = Some(*now);
            if state.progress() < 1.0 {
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
        let state = tree.state.downcast_ref::<ToneFadeState>();
        state.motion.set(theme.motion);
        let progress = state.progress();
        let themed = Theme {
            fade: (progress < 1.0).then_some(Fade {
                from: state.from,
                progress,
            }),
            ..*theme
        };
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            &themed,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}

delegate!(@element ToneFade);
