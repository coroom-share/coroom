use std::collections::HashMap;

use iced_core::widget::Id;
use iced_core::widget::operation::{self, Operation};
use iced_core::{Layout, Rectangle, Vector};

#[derive(Debug, Default)]
pub(super) struct State {
    pub(super) key: Option<u64>,
    pub(super) offset: f32,
    pub(super) offsets: HashMap<u64, f32>,
    pub(super) anchor: Option<Anchor>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Anchor {
    pub(super) path: Vec<usize>,
    pub(super) y: f32,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Scroll {
    pub(super) bounds: Rectangle,
    pub(super) content_bounds: Rectangle,
    pub(super) offset: f32,
}

#[derive(Default)]
pub(super) struct Probe(pub(super) Option<Scroll>);

impl Operation for Probe {
    fn traverse(&mut self, _operate: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn operation::Scrollable,
    ) {
        self.0.get_or_insert(Scroll {
            bounds,
            content_bounds,
            offset: translation.y,
        });
    }
}

pub(super) enum Move {
    By(f32),
    To(f32),
}

impl Operation for Move {
    fn traverse(&mut self, _operate: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        _translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        match *self {
            Move::By(dy) => state.scroll_by(
                operation::scrollable::AbsoluteOffset { x: 0.0, y: dy },
                bounds,
                content_bounds,
            ),
            Move::To(y) => state.scroll_to(operation::scrollable::AbsoluteOffset {
                x: None,
                y: Some(y),
            }),
        }
    }
}

fn blocks<'l>(content: Layout<'l>) -> (Vec<usize>, Vec<Layout<'l>>) {
    let mut path = Vec::new();
    let mut node = content;
    loop {
        let mut children = node.children();
        match (children.next(), children.next()) {
            (Some(only), None) => {
                path.push(0);
                node = only;
            }
            (Some(first), Some(second)) => {
                let mut all = vec![first, second];
                all.extend(children);
                return (path, all);
            }
            (None, _) => return (path, Vec::new()),
        }
    }
}

pub(super) fn pick_anchor(content: Layout<'_>, offset: f32) -> Option<Anchor> {
    let top = content.bounds().y;
    let (path, blocks) = blocks(content);
    blocks
        .iter()
        .position(|block| {
            let bounds = block.bounds();
            bounds.y + bounds.height - top > offset
        })
        .map(|index| {
            let mut path = path.clone();
            path.push(index);
            Anchor {
                path,
                y: blocks[index].bounds().y - top,
            }
        })
}

pub(super) fn find(content: Layout<'_>, path: &[usize]) -> Option<f32> {
    let top = content.bounds().y;
    let mut node = content;
    for &index in path {
        node = node.children().nth(index)?;
    }
    Some(node.bounds().y - top)
}
