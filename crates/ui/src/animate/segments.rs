use std::cell::Cell;

use iced_core::widget::{Tree, tree};
use iced_core::{
    Background, Clipboard, Color, Event, Layout, Rectangle, Shell, mouse, renderer, window,
};
use iced_widget::button::Status;

use crate::motion::{Instant, Motion, Spring, Token};
use crate::sound::Cue;
use crate::style::ButtonClass;
use crate::{Element, Renderer, Theme};

pub struct Segments<'a, M> {
    content: Element<'a, M>,
    selected: Option<usize>,
    thumb: ButtonClass,
    stops: Option<Vec<usize>>,
}

impl<'a, M> Segments<'a, M> {
    pub fn new(
        content: impl Into<Element<'a, M>>,
        selected: Option<usize>,
        thumb: ButtonClass,
    ) -> Self {
        Self {
            content: content.into(),
            selected,
            thumb,
            stops: None,
        }
    }

    pub fn stops(mut self, stops: Vec<usize>) -> Self {
        self.stops = Some(stops);
        self
    }

    fn segment_bounds(&self, layout: Layout<'_>) -> Vec<Rectangle> {
        let children: Vec<Rectangle> = layout.children().map(|child| child.bounds()).collect();
        match &self.stops {
            None => children,
            Some(stops) => stops
                .iter()
                .filter_map(|index| children.get(*index).copied())
                .collect(),
        }
    }
}

#[derive(Debug)]
struct SegmentsState {
    spring: Spring,
    selected: Option<usize>,
    now: Option<Instant>,
    motion: Cell<Motion>,
}

impl SegmentsState {
    fn position(&self) -> f32 {
        match self.now {
            Some(now) => self.spring.value(now),
            None => self.spring.target(),
        }
    }
}

pub(super) fn thumb_bounds(segments: &[Rectangle], position: f32) -> Option<Rectangle> {
    let last = segments.len().checked_sub(1)?;
    let position = position.clamp(0.0, last as f32);
    let index = (position.floor() as usize).min(last);
    let next = (index + 1).min(last);
    let t = position - index as f32;
    let (a, b) = (segments[index], segments[next]);
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    Some(Rectangle {
        x: lerp(a.x, b.x),
        y: lerp(a.y, b.y),
        width: lerp(a.width, b.width),
        height: lerp(a.height, b.height),
    })
}

impl<M> iced_core::Widget<M, Theme, Renderer> for Segments<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SegmentsState>()
    }

    fn state(&self) -> tree::State {
        let motion = Motion::FULL;
        tree::State::new(SegmentsState {
            spring: motion.spring(Token::Panel, self.selected.unwrap_or(0) as f32),
            selected: self.selected,
            now: None,
            motion: Cell::new(motion),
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
        let state = tree.state.downcast_mut::<SegmentsState>();
        if state.selected != self.selected {
            let now = state.now.unwrap_or_else(Instant::now);
            state
                .spring
                .set_settle(state.motion.get().spring_settle(Token::Panel));
            match (state.selected, self.selected) {
                (Some(_), Some(to)) => {
                    state.spring.go(to as f32, now);
                    crate::sound::cue(Cue::Navigate);
                }
                (None, Some(to)) => {
                    state.spring = state.motion.get().spring(Token::Panel, to as f32);
                }
                (_, None) => {}
            }
            state.selected = self.selected;
            shell.request_redraw();
        }
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.now = Some(*now);
            if state.spring.is_animating(*now) {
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
        use iced_core::Renderer as _;

        let state = tree.state.downcast_ref::<SegmentsState>();
        state.motion.set(theme.motion);
        if state.selected.is_some()
            && let Some(bounds) = thumb_bounds(&self.segment_bounds(layout), state.position())
        {
            let thumb = theme.button_style(self.thumb, Status::Active);
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: thumb.border,
                    shadow: thumb.shadow,
                    snap: thumb.snap,
                },
                thumb
                    .background
                    .unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }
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

delegate!(@element Segments);
