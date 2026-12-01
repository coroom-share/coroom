use std::hash::{DefaultHasher, Hash, Hasher};

use iced_core::widget::Tree;
use iced_core::{Alignment, Layout, Length, Padding, Rectangle, Size, layout, mouse, renderer};
use iced_widget::{Row, column, container, row, scrollable, stack};

use super::{secondary, title};
use crate::animate::button;
use crate::style::{ButtonClass, ContainerClass};
use crate::tokens::{size, space as gap};
use crate::{Element, Renderer, Theme};

pub fn page_header<'a, M: 'a>(
    title_text: impl iced_widget::text::IntoFragment<'a>,
    subtitle: Option<String>,
    actions: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let mut texts = column![title(title_text)].spacing(4);
    if let Some(subtitle) = subtitle {
        texts = texts.push(secondary(subtitle));
    }
    row![
        texts.width(Length::Fill),
        Row::with_children(actions)
            .spacing(gap::XS)
            .align_y(Alignment::Center)
    ]
    .spacing(gap::M)
    .align_y(Alignment::Center)
    .into()
}

pub fn page<'a, M: 'a>(key: impl Hash, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    crate::scroll::Anchored::new(
        hasher.finish(),
        scrollable(
            container(container(content).max_width(size::CONTENT))
                .padding(Padding::from([gap::L, gap::XL]))
                .center_x(Length::Fill),
        )
        .height(Length::Fill),
    )
    .into()
}

pub fn card<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content)
        .padding(gap::M)
        .width(Length::Fill)
        .class(ContainerClass::Card)
        .into()
}

pub fn card_button<'a, M: Clone + 'a>(
    content: impl Into<Element<'a, M>>,
    on_press: Option<M>,
) -> Element<'a, M> {
    button(content)
        .padding(gap::M)
        .width(Length::Fill)
        .class(ButtonClass::Card)
        .on_press_maybe(on_press)
        .into()
}

pub fn equal_height_row<'a, M: 'a>(
    cards: impl Fn(bool) -> Vec<Element<'a, M>>,
    spacing: f32,
) -> Element<'a, M> {
    stack![
        Measure {
            content: Row::with_children(cards(false))
                .spacing(spacing)
                .height(Length::Shrink)
                .into(),
        },
        Row::with_children(cards(true))
            .spacing(spacing)
            .height(Length::Fill),
    ]
    .into()
}

struct Measure<'a, M> {
    content: Element<'a, M>,
}

impl<'a, M: 'a> iced_core::Widget<M, Theme, Renderer> for Measure<'a, M> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
}

impl<'a, M: 'a> From<Measure<'a, M>> for Element<'a, M> {
    fn from(measure: Measure<'a, M>) -> Self {
        Element::new(measure)
    }
}
