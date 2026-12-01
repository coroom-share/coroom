use iced_core::renderer::Quad;
use iced_core::widget::Tree;
use iced_core::{Alignment, Layout, Length, Padding, Rectangle, Size, layout, mouse, renderer};
use iced_widget::{column, container, row};

use crate::style::ContainerClass;
use crate::tokens::{space as gap, ticket as perforation};
use crate::{Element, Renderer, Theme};

pub fn perforation_dots(height: f32) -> Vec<f32> {
    if height < perforation::DOT {
        return Vec::new();
    }
    let count = ((height - perforation::DOT) / perforation::PITCH).floor() as usize + 1;
    let used = (count - 1) as f32 * perforation::PITCH + perforation::DOT;
    let start = ((height - used) / 2.0).floor();
    (0..count)
        .map(|index| start + index as f32 * perforation::PITCH)
        .collect()
}

struct Perforation;

impl<M> iced_core::Widget<M, Theme, Renderer> for Perforation {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(perforation::DOT), Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fixed(perforation::DOT), Length::Fill, Size::ZERO))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        use iced_core::Renderer as _;

        let bounds = layout.bounds();
        let color = theme.palette.outline.color();
        for offset in perforation_dots(bounds.height) {
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y + offset,
                        width: perforation::DOT,
                        height: perforation::DOT,
                    },
                    border: iced_core::border::rounded(perforation::DOT / 2.0),
                    ..Quad::default()
                },
                color,
            );
        }
    }
}

fn ticket_row<'a, M: 'a>(
    body: impl Into<Element<'a, M>>,
    stub: impl Into<Element<'a, M>>,
    height: Length,
) -> iced_widget::Row<'a, M, Theme, Renderer> {
    row![
        container(body)
            .padding(Padding::from([gap::S, gap::M]))
            .width(Length::Fill),
        container(Element::new(Perforation)).padding(Padding::from([gap::XS, 0.0])),
        container(stub).padding(Padding::from([gap::S, gap::M])),
    ]
    .height(height)
    .align_y(Alignment::Center)
}

pub fn ticket<'a, M: 'a>(
    body: impl Into<Element<'a, M>>,
    stub: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    ticket_with_height(body, stub, Length::Shrink)
}

pub fn ticket_with_height<'a, M: 'a>(
    body: impl Into<Element<'a, M>>,
    stub: impl Into<Element<'a, M>>,
    height: Length,
) -> Element<'a, M> {
    container(ticket_row(body, stub, height))
        .width(Length::Fill)
        .height(height)
        .class(ContainerClass::Ticket)
        .into()
}

pub fn ticket_with_footer<'a, M: 'a>(
    body: impl Into<Element<'a, M>>,
    stub: impl Into<Element<'a, M>>,
    footer: impl Into<Element<'a, M>>,
    height: Length,
) -> Element<'a, M> {
    container(column![
        ticket_row(body, stub, Length::Fill),
        container(footer).padding(Padding {
            top: 0.0,
            right: gap::M,
            bottom: gap::S,
            left: gap::M,
        }),
    ])
    .width(Length::Fill)
    .height(height)
    .class(ContainerClass::Ticket)
    .into()
}

pub fn ticket_accent<'a, M: 'a>(
    body: impl Into<Element<'a, M>>,
    stub: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    container(ticket_row(body, stub, Length::Shrink))
        .width(Length::Fill)
        .class(ContainerClass::CardAccent)
        .into()
}
