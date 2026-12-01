use iced_core::{Background, Color};
use iced_widget::overlay::menu;
use iced_widget::{container, pick_list, scrollable};

use super::{Theme, outline};
use crate::tokens::radius;

impl scrollable::Catalog for Theme {
    type Class<'a> = ();

    fn default<'a>() -> Self::Class<'a> {}

    fn style(&self, _class: &Self::Class<'_>, status: scrollable::Status) -> scrollable::Style {
        let p = &self.palette;
        let (hovered, dragged) = match status {
            scrollable::Status::Active { .. } => (false, false),
            scrollable::Status::Hovered {
                is_vertical_scrollbar_hovered,
                is_horizontal_scrollbar_hovered,
                ..
            } => (
                is_vertical_scrollbar_hovered || is_horizontal_scrollbar_hovered,
                false,
            ),
            scrollable::Status::Dragged { .. } => (true, true),
        };
        let scroller = scrollable::Scroller {
            background: Background::Color(p.text_secondary.alpha(if dragged {
                0.8
            } else if hovered {
                0.6
            } else {
                0.35
            })),
            border: outline(Color::TRANSPARENT, 0.0, radius::PILL),
        };
        let rail = scrollable::Rail {
            background: None,
            border: outline(Color::TRANSPARENT, 0.0, radius::PILL),
            scroller,
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
            auto_scroll: scrollable::AutoScroll {
                background: Background::Color(p.dialog.color()),
                border: outline(p.border.color(), 1.0, radius::PILL),
                shadow: self.shadow(8.0, 2.0, 0.15, 0.4),
                icon: p.text.color(),
            },
        }
    }
}

impl menu::Catalog for Theme {
    type Class<'a> = ();

    fn default<'a>() -> <Self as menu::Catalog>::Class<'a> {}

    fn style(&self, _class: &<Self as menu::Catalog>::Class<'_>) -> menu::Style {
        let p = &self.palette;
        menu::Style {
            background: Background::Color(p.dialog.color()),
            border: outline(p.border.color(), 1.0, radius::CONTROL),
            text_color: p.text.color(),
            selected_text_color: p.text.color(),
            selected_background: Background::Color(p.highlight.color()),
            shadow: self.shadow(16.0, 4.0, 0.15, 0.45),
        }
    }
}

impl pick_list::Catalog for Theme {
    type Class<'a> = ();

    fn default<'a>() -> <Self as pick_list::Catalog>::Class<'a> {}

    fn style(
        &self,
        _class: &<Self as pick_list::Catalog>::Class<'_>,
        status: pick_list::Status,
    ) -> pick_list::Style {
        let p = &self.palette;
        let background = match status {
            pick_list::Status::Active => p.button,
            pick_list::Status::Hovered | pick_list::Status::Opened { .. } => p.button_hover,
        };
        pick_list::Style {
            text_color: p.text.color(),
            placeholder_color: p.text_secondary.color(),
            handle_color: p.text_secondary.color(),
            background: Background::Color(background.color()),
            border: match status {
                pick_list::Status::Opened { .. } => outline(p.focus.color(), 2.0, radius::CONTROL),
                pick_list::Status::Hovered => {
                    outline(p.text_secondary.color(), 1.0, radius::CONTROL)
                }
                pick_list::Status::Active => outline(p.outline.color(), 1.0, radius::CONTROL),
            },
        }
    }
}
