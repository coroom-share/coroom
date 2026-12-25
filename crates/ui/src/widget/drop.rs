use std::cell::RefCell;

use iced_core::svg::{Handle, Renderer as _, Svg};
use iced_core::widget::{Tree, tree};
use iced_core::{Alignment, Layout, Length, Rectangle, Size, layout, mouse, renderer};
use iced_widget::{center, column, stack};

use super::strong;
use crate::icon::{Icon, icon_with};
use crate::style::{ContainerClass, SvgClass};
use crate::tokens::{radius, size, space as gap};
use crate::{Element, Renderer, Theme};

const LINE: f32 = 2.0;

pub fn dashed_outline(width: f32, height: f32) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\"><rect \
         x=\"{inset}\" y=\"{inset}\" width=\"{inner_width}\" height=\"{inner_height}\" rx=\"{rx}\" \
         fill=\"none\" stroke=\"currentColor\" stroke-width=\"{LINE}\" stroke-dasharray=\"6 4\"/></svg>",
        inset = LINE / 2.0,
        inner_width = width - LINE,
        inner_height = height - LINE,
        rx = radius::CARD - LINE / 2.0,
    )
}

struct Dashes;

type Drawn = RefCell<Option<(Size, Handle)>>;

impl<M> iced_core::Widget<M, Theme, Renderer> for Dashes {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Drawn>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Drawn::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let size = bounds.size();
        let mut drawn = tree.state.downcast_ref::<Drawn>().borrow_mut();
        if drawn.as_ref().is_none_or(|(known, _)| *known != size) {
            let outline = dashed_outline(size.width.ceil(), size.height.ceil());
            *drawn = Some((size, Handle::from_memory(outline.into_bytes())));
        }
        if let Some((_, handle)) = drawn.as_ref() {
            renderer.draw_svg(
                Svg::new(handle.clone()).color(theme.palette.focus.color()),
                bounds,
                bounds,
            );
        }
    }
}

pub fn drop_target<'a, M: 'a>(label: impl iced_widget::text::IntoFragment<'a>) -> Element<'a, M> {
    let content = column![
        icon_with(Icon::Image, size::ICON_LARGE, SvgClass::Accent),
        strong(label)
    ]
    .spacing(gap::XS)
    .align_x(Alignment::Center);
    stack![
        center(content).class(ContainerClass::DropTarget),
        Element::new(Dashes)
    ]
    .into()
}
