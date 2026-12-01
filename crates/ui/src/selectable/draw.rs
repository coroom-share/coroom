use iced_core::Renderer as _;
use iced_core::text::{Paragraph as _, Renderer as _};
use iced_core::widget::text::Catalog as _;
use iced_core::{Pixels, Point, Rectangle, Size, Vector, renderer};

use super::Selectable;
use super::state::State;
use crate::{Renderer, Theme};

impl<Message> Selectable<'_, Message> {
    pub(super) fn paint(
        &self,
        state: &State,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        bounds: Rectangle,
        viewport: &Rectangle,
    ) {
        let color = theme
            .style(&self.class)
            .color
            .unwrap_or(defaults.text_color);
        let selection = self
            .selection
            .unwrap_or_else(|| theme.palette.accent_bg.alpha(0.35));
        let link_color = self.link_color.unwrap_or(color);
        let size = state.shape.map_or(14.0, |shape| shape.size.0);
        let line_height = self.line_height.to_absolute(Pixels(size)).0;
        let underline = size + (line_height - size) / 2.0 - size * 0.08;
        for line in &state.lines {
            let origin = Vector::new(bounds.x, bounds.y + line.top);
            for (index, piece) in line.pieces.iter().enumerate() {
                if !piece.selected && piece.link.is_none() {
                    continue;
                }
                for region in line.paragraph.span_bounds(index) {
                    if piece.selected {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: region + origin,
                                ..renderer::Quad::default()
                            },
                            selection,
                        );
                    }
                    if piece.link.is_some() {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle::new(
                                    region.position() + origin + Vector::new(0.0, underline),
                                    Size::new(region.width, 1.0),
                                ),
                                ..renderer::Quad::default()
                            },
                            link_color,
                        );
                    }
                }
            }
            renderer.fill_paragraph(&line.paragraph, Point::ORIGIN + origin, color, *viewport);
        }
    }
}
