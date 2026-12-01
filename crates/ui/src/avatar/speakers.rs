use iced_core::text::Wrapping;
use iced_core::{Alignment, Padding};
use iced_widget::{Column, container, row, text};

use super::{AvatarImage, RING_PADDING, ringed};
use crate::font::SEMIBOLD;
use crate::style::{ContainerClass, Surface, TextClass};
use crate::tokens::{space, text as type_size};
use crate::widget::{ellipsize, seat_outline};
use crate::{Element, Theme};

#[derive(Debug, Clone, Copy)]
pub struct Speaker<'a> {
    pub name: &'a str,
    pub picture: Option<&'a AvatarImage>,
}

pub const SPEAKERS_MAX_ROWS: usize = 4;

pub const SPEAKER_AVATAR: f32 = 22.0;

pub const SPEAKER_NAME_MAX: usize = 24;

pub fn speaker_rows(count: usize, max: usize) -> (usize, usize) {
    if count <= max {
        (count, 0)
    } else {
        let shown = max.saturating_sub(1);
        (shown, count - shown)
    }
}

pub fn speakers<'a, M: 'a>(
    theme: &Theme,
    people: &[Speaker<'_>],
    more: impl Fn(usize) -> String,
) -> Option<Element<'a, M>> {
    if people.is_empty() {
        return None;
    }
    let (shown, rest) = speaker_rows(people.len(), SPEAKERS_MAX_ROWS);
    let line = |leading: Element<'a, M>, label: String| -> Element<'a, M> {
        row![
            leading,
            text(label)
                .size(type_size::SECONDARY)
                .font(SEMIBOLD)
                .class(TextClass::Overlay)
                .wrapping(Wrapping::None),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .into()
    };
    let mut column = Column::new().spacing(space::XS);
    for person in &people[..shown] {
        let ring = ringed(theme, person.name, person.picture, SPEAKER_AVATAR, true);
        column = column.push(line(
            ring,
            ellipsize(person.name, SPEAKER_NAME_MAX).into_owned(),
        ));
    }
    if rest > 0 {
        let count = seat_outline(format!("+{rest}"), SPEAKER_AVATAR, Surface::Overlay);
        column = column.push(line(
            container(count).padding(RING_PADDING).into(),
            more(rest),
        ));
    }
    Some(
        container(column)
            .padding(Padding::from([6.0, 12.0]))
            .class(ContainerClass::Overlay)
            .into(),
    )
}
