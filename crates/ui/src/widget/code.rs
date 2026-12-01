use iced_core::text::Wrapping;
use iced_core::{Alignment, Length};
use iced_widget::{Row, container, text};

use super::cap_centered;
use crate::Element;
use crate::font::SEMIBOLD;
use crate::style::ContainerClass;
use crate::tokens::sign;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CodeSize {
    #[default]
    Large,
    Small,
}

impl CodeSize {
    pub fn cell(self) -> sign::Cell {
        match self {
            CodeSize::Large => sign::LARGE,
            CodeSize::Small => sign::SMALL,
        }
    }
}

pub fn code_groups(code: &str) -> Vec<String> {
    let characters: Vec<char> = code
        .chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_uppercase)
        .collect();
    characters
        .chunks(sign::GROUP)
        .map(|group| group.iter().collect())
        .collect()
}

pub fn code_width(characters: usize, size: CodeSize) -> f32 {
    let cell = size.cell();
    let groups = characters.div_ceil(sign::GROUP);
    let inner_gaps = characters.saturating_sub(groups);
    characters as f32 * cell.width
        + inner_gaps as f32 * cell.gap
        + groups.saturating_sub(1) as f32 * cell.group_gap
}

pub fn code_cells<'a, M: 'a>(code: &str, size: CodeSize) -> Element<'a, M> {
    let cell = size.cell();
    let groups = code_groups(code).into_iter().map(|group| {
        let cells = group.chars().map(|character| {
            container(cap_centered(
                text(character.to_string())
                    .size(cell.text)
                    .font(SEMIBOLD)
                    .wrapping(Wrapping::None),
                cell.text,
            ))
            .center_x(Length::Fixed(cell.width))
            .center_y(Length::Fixed(cell.height))
            .class(ContainerClass::CodeCell {
                radius: cell.radius,
            })
            .into()
        });
        Row::with_children(cells).spacing(cell.gap).into()
    });
    Row::with_children(groups)
        .spacing(cell.group_gap)
        .align_y(Alignment::Center)
        .into()
}
