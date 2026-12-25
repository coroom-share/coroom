use iced_core::{Color, Shadow, Vector};
use iced_widget::container::Style;

use super::{ContainerClass, fill};
use crate::style::{Theme, outline};
use crate::tokens::radius;

impl Theme {
    pub(super) fn plane_style(&self, class: ContainerClass) -> Option<Style> {
        let p = &self.palette;
        let none = Style::default();
        let plain = |background: Color| Style {
            background: fill(background),
            text_color: Some(p.text.color()),
            ..none
        };
        Some(match class {
            ContainerClass::Window => plain(p.window.color()),
            ContainerClass::Sidebar => plain(p.sidebar.color()),
            ContainerClass::Headerbar => plain(p.card.color()),
            ContainerClass::Card | ContainerClass::Ticket => Style {
                background: fill(p.card.color()),
                text_color: Some(p.text.color()),
                border: outline(p.border.color(), 1.0, radius::CARD),
                shadow: Shadow::default(),
                snap: true,
            },
            ContainerClass::CardAccent => Style {
                background: fill(p.highlight.color()),
                text_color: Some(p.text.color()),
                border: outline(p.focus.color(), 1.5, radius::CARD),
                shadow: Shadow::default(),
                snap: true,
            },
            ContainerClass::CodeCell { radius } => Style {
                background: fill(p.highlight.color()),
                text_color: Some(p.text.color()),
                border: outline(Color::TRANSPARENT, 0.0, radius),
                shadow: Shadow::default(),
                snap: true,
            },
            ContainerClass::Dialog => Style {
                background: fill(p.dialog.color()),
                text_color: Some(p.text.color()),
                border: outline(p.border.color(), 1.0, radius::DIALOG),
                shadow: self.shadow(28.0, 8.0, 0.22, 0.55),
                snap: true,
            },
            ContainerClass::Code => Style {
                background: fill(p.window.color()),
                text_color: Some(p.text.color()),
                border: outline(p.border.color(), 1.0, radius::CONTROL),
                ..none
            },
            ContainerClass::Skeleton => Style {
                background: fill(p.skeleton.color()),
                border: outline(Color::TRANSPARENT, 0.0, radius::CONTROL),
                ..none
            },
            ContainerClass::DropTarget => Style {
                background: fill(p.selected.alpha(0.92)),
                text_color: Some(p.text.color()),
                border: outline(Color::TRANSPARENT, 0.0, radius::CARD),
                ..none
            },
            ContainerClass::Keycap => Style {
                background: fill(p.button.color()),
                text_color: Some(p.text.color()),
                border: outline(p.border.color(), 1.0, radius::CELL),
                shadow: Shadow {
                    color: p.border.color(),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 0.0,
                },
                snap: true,
            },
            ContainerClass::Segmented => Style {
                background: fill(p.button.color()),
                border: outline(Color::TRANSPARENT, 0.0, radius::CONTROL),
                ..none
            },
            _ => return None,
        })
    }
}
