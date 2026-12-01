use std::ops::Range;

use iced_core::mouse::Click;
use iced_core::text::{LineHeight, Paragraph, Wrapping};
use iced_core::{Color, Font, Pixels, Point, Size, keyboard};

use super::text::{bounds, clip, floor_boundary, line_ranges, ordered, pieces, shape_line};
use crate::Renderer;

pub(super) type Para = <Renderer as iced_core::text::Renderer>::Paragraph;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shape {
    pub(super) width: f32,
    pub(super) size: Pixels,
    pub(super) font: Font,
    pub(super) line_height: LineHeight,
    pub(super) wrapping: Wrapping,
    pub(super) link_color: Option<Color>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Piece {
    pub(super) range: Range<usize>,
    pub(super) link: Option<usize>,
    pub(super) selected: bool,
}

pub(super) struct Line {
    pub(super) range: Range<usize>,
    pub(super) pieces: Vec<Piece>,
    selected: Option<Range<usize>>,
    pub(super) paragraph: Para,
    pub(super) top: f32,
    pub(super) height: f32,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) content: String,
    pub(super) links: Vec<(Range<usize>, String)>,
    pub(super) shape: Option<Shape>,
    pub(super) lines: Vec<Line>,
    pub(super) anchor: usize,
    pub(super) head: usize,
    pub(super) dragging: bool,
    pub(super) pressed_link: Option<usize>,
    pub(super) hovered_link: Option<usize>,
    pub(super) last_click: Option<Click>,
    pub(super) modifiers: keyboard::Modifiers,
}

impl State {
    pub(super) fn selection(&self) -> Option<Range<usize>> {
        ordered(self.anchor, self.head)
    }

    pub(super) fn selected_text(&self) -> Option<String> {
        self.selection()
            .and_then(|range| self.content.get(range))
            .map(str::to_owned)
    }

    pub(super) fn select(&mut self, anchor: usize, head: usize) -> bool {
        let changed = (self.anchor, self.head) != (anchor, head);
        self.anchor = anchor;
        self.head = head;
        changed
    }

    pub(super) fn rebuild(&mut self, shape: Shape) {
        self.shape = Some(shape);
        let selection = self.selection();
        self.lines = line_ranges(&self.content)
            .into_iter()
            .map(|range| {
                let selected = clip(selection.clone(), &range);
                let pieces = pieces(&range, &self.links, selected.clone());
                let paragraph = shape_line(&self.content, &pieces, shape);
                Line {
                    range,
                    pieces,
                    selected,
                    paragraph,
                    top: 0.0,
                    height: 0.0,
                }
            })
            .collect();
        self.place();
    }

    pub(super) fn reselect(&mut self) {
        let Some(shape) = self.shape else {
            return;
        };
        let selection = self.selection();
        for line in &mut self.lines {
            let selected = clip(selection.clone(), &line.range);
            if selected != line.selected {
                line.pieces = pieces(&line.range, &self.links, selected.clone());
                line.paragraph = shape_line(&self.content, &line.pieces, shape);
                line.selected = selected;
            }
        }
    }

    pub(super) fn resize(&mut self, shape: Shape) {
        self.shape = Some(shape);
        for line in &mut self.lines {
            line.paragraph.resize(bounds(shape.width));
        }
        self.place();
    }

    fn place(&mut self) {
        let mut top = 0.0;
        for line in &mut self.lines {
            line.top = top;
            line.height = line.paragraph.min_bounds().height;
            top += line.height;
        }
    }

    pub(super) fn size(&self) -> Size {
        let width = self
            .lines
            .iter()
            .map(|line| line.paragraph.min_bounds().width)
            .fold(0.0, f32::max);
        let height = self.lines.last().map_or(0.0, |line| line.top + line.height);
        Size::new(width, height)
    }

    pub(super) fn offset_at(&self, point: Point) -> usize {
        if point.y < 0.0 {
            return 0;
        }
        let Some(line) = self
            .lines
            .iter()
            .find(|line| point.y < line.top + line.height)
        else {
            return self.content.len();
        };
        let local = Point::new(
            point.x.max(0.0),
            (point.y - line.top).clamp(0.0, (line.height - 0.5).max(0.0)),
        );
        let len = line.range.len();
        let index = match line.paragraph.hit_test(local) {
            Some(hit) => hit.cursor().min(len),
            None if point.x <= 0.0 => 0,
            None => len,
        };
        floor_boundary(&self.content, line.range.start + index)
    }

    pub(super) fn over_text(&self, point: Point) -> bool {
        const SLACK: f32 = 0.5;
        let Some(line) = self
            .lines
            .iter()
            .find(|line| point.y >= line.top && point.y < line.top + line.height)
        else {
            return false;
        };
        let local = Point::new(point.x, point.y - line.top);
        (0..line.pieces.len())
            .flat_map(|span| line.paragraph.span_bounds(span))
            .any(|rect| rect.expand(SLACK).contains(local))
    }

    pub(super) fn link_at(&self, point: Point) -> Option<usize> {
        let line = self
            .lines
            .iter()
            .find(|line| (line.top..line.top + line.height).contains(&point.y))?;
        let span = line
            .paragraph
            .hit_span(Point::new(point.x, point.y - line.top))?;
        line.pieces.get(span)?.link
    }
}
