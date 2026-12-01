mod anchor;
mod widget;

use crate::Element;

pub struct Anchored<'a, M> {
    key: u64,
    content: Element<'a, M>,
}

impl<'a, M> Anchored<'a, M> {
    pub fn new(key: u64, content: impl Into<Element<'a, M>>) -> Self {
        Self {
            key,
            content: content.into(),
        }
    }
}

impl<'a, M: 'a> From<Anchored<'a, M>> for Element<'a, M> {
    fn from(anchored: Anchored<'a, M>) -> Self {
        Element::new(anchored)
    }
}
