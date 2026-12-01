mod widget;

use std::sync::{Arc, Mutex, PoisonError};

use iced_core::alignment::{Horizontal, Vertical};
use iced_core::{Alignment, Size};
use iced_widget::Space;

use crate::Element;

pub struct Reserve<'a, M> {
    children: Vec<Element<'a, M>>,
    align_x: Alignment,
    align_y: Alignment,
    keep_widest: bool,
    shared: Option<(SharedWidest, String)>,
}

#[derive(Debug, Default)]
struct Widest(Size);

#[derive(Debug, Clone, Default)]
pub struct SharedWidest(Arc<Mutex<(String, Size)>>);

impl SharedWidest {
    pub fn get(&self, key: &str) -> Size {
        let guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.0 == key { guard.1 } else { Size::ZERO }
    }

    pub(super) fn widen(&self, key: &str, size: Size) -> Size {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.0 != key {
            *guard = (key.to_owned(), Size::ZERO);
        }
        guard.1 = guard.1.max(size);
        guard.1
    }
}

impl<'a, M: 'a> Reserve<'a, M> {
    pub fn new(
        samples: impl IntoIterator<Item = Element<'a, M>>,
        content: Option<Element<'a, M>>,
    ) -> Self {
        let mut children = vec![content.unwrap_or_else(|| Space::new().into())];
        children.extend(samples);
        Self {
            children,
            align_x: Alignment::Start,
            align_y: Alignment::Center,
            keep_widest: false,
            shared: None,
        }
    }

    pub fn keep_widest(mut self) -> Self {
        self.keep_widest = true;
        self
    }

    pub fn keep_widest_in(mut self, widest: &SharedWidest, key: impl Into<String>) -> Self {
        self.shared = Some((widest.clone(), key.into()));
        self
    }

    pub fn align_x(mut self, align: impl Into<Horizontal>) -> Self {
        self.align_x = align.into().into();
        self
    }

    pub fn align_y(mut self, align: impl Into<Vertical>) -> Self {
        self.align_y = align.into().into();
        self
    }
}

impl<'a, M: 'a> From<Reserve<'a, M>> for Element<'a, M> {
    fn from(reserve: Reserve<'a, M>) -> Self {
        Element::new(reserve)
    }
}
