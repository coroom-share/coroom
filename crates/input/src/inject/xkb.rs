use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;

use xkbcommon::xkb;
use xkbcommon::xkb::compose;

use crate::keymap::evdev as codes;

#[cfg(test)]
mod tests;

mod index;
mod keymap;
mod search;
use index::*;
pub use keymap::TextKeymap;
use search::*;

const MAX_KEYMAP_BYTES: u32 = 16 * 1024 * 1024;

const EVDEV_OFFSET: u32 = 8;

const MAX_X11_KEYCODE: u32 = 255;

const UNICODE_KEYSYM: u32 = 0x0100_0000;

const DEAD_KEYSYMS: std::ops::RangeInclusive<u32> = 0xfe50..=0xfe93;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compose<'a> {
    Host,
    Locale(&'a str),
    Rules(&'a str),
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyboardState {
    pub group: u32,
    pub latched: xkb::ModMask,
    pub locked: xkb::ModMask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stroke {
    pub key: u16,
    pub shift: Option<u16>,
    pub level3: Option<u16>,
}

impl Stroke {
    fn rank(&self) -> (bool, u8, u16) {
        (
            u32::from(self.key) + EVDEV_OFFSET > MAX_X11_KEYCODE,
            u8::from(self.shift.is_some()) + u8::from(self.level3.is_some()),
            self.key,
        )
    }

    pub fn modifiers(&self) -> impl DoubleEndedIterator<Item = u16> + Clone {
        [self.shift, self.level3].into_iter().flatten()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Typing {
    strokes: [Stroke; 2],
    len: usize,
}

impl Typing {
    fn one(stroke: Stroke) -> Self {
        Self {
            strokes: [stroke; 2],
            len: 1,
        }
    }

    fn two(dead: Stroke, base: Stroke) -> Self {
        Self {
            strokes: [dead, base],
            len: 2,
        }
    }

    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes[..self.len]
    }

    fn rank(&self) -> (bool, u8, u16) {
        self.strokes()
            .iter()
            .map(Stroke::rank)
            .fold((false, 0, 0), |(far, mods, key), (f, m, k)| {
                (far || f, mods + m, key.max(k))
            })
    }
}

#[derive(Debug, Default)]
struct Group {
    keys: HashMap<u32, Vec<u16>>,
    composed: HashMap<char, Vec<(u32, u32)>>,
    modifiers: Vec<(u16, xkb::ModMask)>,
    shift: Vec<u16>,
    shift_mask: xkb::ModMask,
    level3: Vec<u16>,
    level3_mask: xkb::ModMask,
}
