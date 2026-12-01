mod widget;

use iced_core::text::Wrapping;
use iced_core::widget::Tree;
use iced_core::{Length, Size, layout};

use crate::widget::Text;
use crate::{Element, Renderer};

type Style<'a> = Box<dyn Fn(String) -> Text<'a> + 'a>;

pub struct OneLine<'a, M> {
    full: String,
    style: Style<'a>,
    width: Length,
    inner: Option<Element<'a, M>>,
}

#[derive(Debug, Default)]
struct Cut {
    key: Option<(String, u32)>,
    shown: Option<String>,
}

impl<'a, M: 'a> OneLine<'a, M> {
    pub fn new(full: impl Into<String>, style: impl Fn(String) -> Text<'a> + 'a) -> Self {
        Self {
            full: full.into(),
            style: Box::new(style),
            width: Length::Shrink,
            inner: None,
        }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    fn text(&self, content: String) -> Text<'a> {
        (self.style)(content).wrapping(Wrapping::None)
    }

    fn measure(&self, content: String, renderer: &Renderer, height: f32) -> f32 {
        let mut element: Element<'a, M> = self.text(content).into();
        let mut tree = Tree::new(&element);
        let free = layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, height));
        element
            .as_widget_mut()
            .layout(&mut tree, renderer, &free)
            .size()
            .width
    }

    fn cut(&self, max: f32, renderer: &Renderer, height: f32) -> Option<String> {
        if !max.is_finite() || self.measure(self.full.clone(), renderer, height) <= max + 0.5 {
            return None;
        }
        let chars: Vec<char> = self.full.chars().collect();
        let with = |kept: usize| {
            let prefix: String = chars[..kept].iter().collect();
            format!("{}…", prefix.trim_end())
        };
        let (mut low, mut high) = (0, chars.len().saturating_sub(1));
        while low < high {
            let middle = (low + high).div_ceil(2);
            if self.measure(with(middle), renderer, height) <= max + 0.5 {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        Some(with(low))
    }
}

impl<'a, M: 'a> From<OneLine<'a, M>> for Element<'a, M> {
    fn from(line: OneLine<'a, M>) -> Self {
        Element::new(line)
    }
}
