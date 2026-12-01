use iced_core::Length;
use iced_core::alignment::{Horizontal, Vertical};
use iced_core::image::Handle;
use iced_widget::{Space, container, image, stack};

use crate::style::{ContainerClass, Surface, image_radius, seat_radius};
use crate::theme::Tone;
use crate::tokens::seat;
use crate::widget::{avatar, slot};
use crate::{Element, Theme};

mod plan;
mod row;
mod speakers;

#[cfg(test)]
mod tests;

pub use plan::{SeatNames, SeatPlan, SeatRow, Seated, seat_plan};
pub use row::seat_row;
pub use speakers::{
    SPEAKER_AVATAR, SPEAKER_NAME_MAX, SPEAKERS_MAX_ROWS, Speaker, speaker_rows, speakers,
};

#[derive(Debug, Clone, PartialEq)]
pub struct AvatarImage {
    largest: (u32, Handle),
    smaller: Vec<(u32, Handle)>,
}

impl AvatarImage {
    pub fn from_rgba_levels(levels: Vec<(u32, Vec<u8>)>) -> Option<Self> {
        if levels
            .iter()
            .any(|(side, pixels)| pixels.len() != (*side as usize).pow(2) * 4)
        {
            return None;
        }
        let mut levels = levels
            .into_iter()
            .map(|(side, pixels)| (side, Handle::from_rgba(side, side, pixels)));
        Some(Self {
            largest: levels.next()?,
            smaller: levels.collect(),
        })
    }

    fn levels(&self) -> impl DoubleEndedIterator<Item = &(u32, Handle)> {
        std::iter::once(&self.largest).chain(&self.smaller)
    }

    pub fn side(&self) -> u32 {
        self.largest.0
    }

    pub fn for_side(&self, side: f32) -> &Handle {
        let wanted = (side * 2.0).ceil() as u32;
        let (_, handle) = self
            .levels()
            .rev()
            .find(|(level, _)| *level >= wanted)
            .unwrap_or(&self.largest);
        handle
    }
}

pub fn avatar_with<'a, M: 'a>(
    theme: &Theme,
    name: &str,
    picture: Option<&AvatarImage>,
    side: f32,
) -> Element<'a, M> {
    match picture {
        Some(picture) => image(picture.for_side(side).clone())
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .border_radius(image_radius(seat_radius(side)))
            .into(),
        None => avatar(theme, name, side),
    }
}

pub const RING_PADDING: f32 = 3.0;

pub fn ringed<'a, M: 'a>(
    theme: &Theme,
    name: &str,
    picture: Option<&AvatarImage>,
    side: f32,
    talking: bool,
) -> Element<'a, M> {
    ring(avatar_with(theme, name, picture, side), side, talking)
}

fn ring<'a, M: 'a>(seat: Element<'a, M>, side: f32, talking: bool) -> Element<'a, M> {
    container(seat)
        .padding(RING_PADDING)
        .class(if talking {
            ContainerClass::SeatRing {
                tone: Tone::Success,
                side,
                gap: RING_PADDING,
            }
        } else {
            ContainerClass::Transparent
        })
        .into()
}

pub fn seat_lamp<'a, M: 'a>(
    theme: &Theme,
    name: &str,
    picture: Option<&AvatarImage>,
    side: f32,
    lamp: Option<Tone>,
    on: Surface,
) -> Element<'a, M> {
    let lamp = lamp.map(|tone| {
        let box_side = seat::lamp(side) + 2.0 * seat::LAMP_GAP;
        crate::animate::ToneFade::new(
            container(Space::new())
                .width(Length::Fixed(box_side))
                .height(Length::Fixed(box_side))
                .class(ContainerClass::SeatLamp { tone, on }),
            tone,
        )
        .into()
    });
    stack![
        avatar_with(theme, name, picture, side),
        container(slot(lamp))
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .align_x(Horizontal::Right)
            .align_y(Vertical::Bottom),
    ]
    .into()
}

pub fn ringed_lamp<'a, M: 'a>(
    theme: &Theme,
    name: &str,
    picture: Option<&AvatarImage>,
    side: f32,
    talking: bool,
    lamp: Option<Tone>,
    on: Surface,
) -> Element<'a, M> {
    ring(
        seat_lamp(theme, name, picture, side, lamp, on),
        side,
        talking,
    )
}
