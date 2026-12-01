use std::ops::Range;

use super::AvatarImage;
use crate::style::Surface;
use crate::theme::Tone;
use crate::tokens::seat;

#[derive(Debug, Clone, Copy)]
pub struct Seated<'a> {
    pub name: &'a str,
    pub picture: Option<&'a AvatarImage>,
    pub lamp: Option<Tone>,
    pub talking: bool,
}

impl<'a> Seated<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            picture: None,
            lamp: None,
            talking: false,
        }
    }

    pub fn picture(mut self, picture: Option<&'a AvatarImage>) -> Self {
        self.picture = picture;
        self
    }

    pub fn lamp(mut self, lamp: Option<Tone>) -> Self {
        self.lamp = lamp;
        self
    }

    pub fn talking(mut self, talking: bool) -> Self {
        self.talking = talking;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SeatNames {
    Hidden,
    #[default]
    Tooltip,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeatRow {
    pub side: f32,
    pub min: usize,
    pub max: usize,
    pub names: SeatNames,
    pub on: Surface,
}

impl Default for SeatRow {
    fn default() -> Self {
        Self {
            side: seat::ROW,
            min: seat::ROW_MIN,
            max: usize::MAX,
            names: SeatNames::default(),
            on: Surface::default(),
        }
    }
}

impl SeatRow {
    pub fn overlay() -> Self {
        Self {
            side: seat::ROW_SMALL,
            on: Surface::Overlay,
            ..Self::default()
        }
    }

    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }

    pub fn min(mut self, min: usize) -> Self {
        self.min = min;
        self
    }

    pub fn max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    pub fn names(mut self, names: SeatNames) -> Self {
        self.names = names;
        self
    }

    pub fn on(mut self, on: Surface) -> Self {
        self.on = on;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatPlan {
    pub shown: usize,
    pub more: usize,
    pub free: usize,
}

impl SeatPlan {
    pub fn seats(&self) -> usize {
        self.shown + usize::from(self.more > 0) + self.free
    }

    pub fn free_numbers(&self) -> Range<usize> {
        let first = self.shown + usize::from(self.more > 0) + 1;
        first..first + self.free
    }
}

pub fn seat_plan(people: usize, min: usize, max: usize) -> SeatPlan {
    let max = max.max(1);
    let (shown, more) = if people <= max {
        (people, 0)
    } else {
        (max - 1, people - (max - 1))
    };
    let taken = shown + usize::from(more > 0);
    SeatPlan {
        shown,
        more,
        free: min.saturating_sub(taken),
    }
}
