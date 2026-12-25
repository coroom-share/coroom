use super::*;
use crate::clip::contents::dib::decode;

mod depths;
mod limits;

const RGB: [u32; 3] = [0x00FF_0000, 0x0000_FF00, 0x0000_00FF];

const ALPHA: u32 = 0xFF00_0000;

struct Dib {
    size: u32,
    width: i32,
    height: i32,
    bits: u16,
    compression: u32,
    used: u32,
    masks: [u32; 4],
    after: Vec<u8>,
}

impl Default for Dib {
    fn default() -> Self {
        Self {
            size: 40,
            width: 2,
            height: 2,
            bits: 32,
            compression: 0,
            used: 0,
            masks: [0; 4],
            after: Vec::new(),
        }
    }
}

impl Dib {
    fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(self.size.to_le_bytes());
        out.extend(self.width.to_le_bytes());
        out.extend(self.height.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(self.bits.to_le_bytes());
        for value in [self.compression, 0, 0, 0, self.used, 0] {
            out.extend(value.to_le_bytes());
        }
        out.extend(self.masks.iter().flat_map(|mask| mask.to_le_bytes()));
        out.resize(self.size as usize, 0);
        out.extend(&self.after);
        out
    }

    fn pixels(&self) -> Option<Vec<[u8; 4]>> {
        match decode(&self.bytes())? {
            Offered::Rgba {
                width,
                height,
                data,
            } => {
                assert_eq!(width, self.width.unsigned_abs());
                assert_eq!(height, self.height.unsigned_abs());
                Some(data.as_chunks().0.to_vec())
            }
            other => panic!("{other:?}"),
        }
    }
}

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

#[test]
fn rows_come_from_the_bottom_unless_the_height_is_negative() {
    let after = words(&[0x030201, 0x060504, 0x090807, 0x0C0B0A]);
    let up = Dib {
        after: after.clone(),
        ..Dib::default()
    };
    let bottom = [[3, 2, 1, 255], [6, 5, 4, 255]];
    let top = [[9, 8, 7, 255], [12, 11, 10, 255]];
    assert_eq!(up.pixels().unwrap(), [top, bottom].concat());
    let down = Dib {
        height: -2,
        after,
        ..Dib::default()
    };
    assert_eq!(down.pixels().unwrap(), [bottom, top].concat());
}

#[test]
fn the_masks_repeated_after_a_long_header_do_not_shift_the_picture() {
    let pixels = [0xFF03_0201, 0x8006_0504, 0x0009_0807, 0xFF0C_0B0A];
    let expected = [
        [9, 8, 7, 0],
        [12, 11, 10, 255],
        [3, 2, 1, 255],
        [6, 5, 4, 128],
    ];
    for size in [56, 108, 124] {
        for (repeated, spare) in [(false, 0), (true, 0), (false, 12), (true, 12)] {
            let mut after = if repeated { words(&RGB) } else { Vec::new() };
            after.extend(words(&pixels));
            after.resize(after.len() + spare, 0xAA);
            let dib = Dib {
                size,
                compression: 3,
                masks: [RGB[0], RGB[1], RGB[2], ALPHA],
                after,
                ..Dib::default()
            };
            assert_eq!(dib.pixels().unwrap(), expected, "{size} {repeated} {spare}");
        }
    }
}

#[test]
fn pixels_equal_to_the_masks_are_not_taken_for_them() {
    let dib = Dib {
        size: 124,
        width: 3,
        height: 1,
        compression: 3,
        masks: [RGB[2], RGB[1], RGB[0], 0],
        after: words(&[RGB[2], RGB[1], RGB[0]]),
        ..Dib::default()
    };
    assert_eq!(
        dib.pixels().unwrap(),
        [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]]
    );
}

#[test]
fn alpha_counts_only_when_the_header_declares_it_and_some_pixel_uses_it() {
    let dib = |size, alpha, first| Dib {
        size,
        width: 2,
        height: 1,
        masks: [0, 0, 0, alpha],
        after: words(&[first, 0x0006_0504]),
        ..Dib::default()
    };
    let drawn = [[3, 2, 1, 128], [6, 5, 4, 0]];
    assert_eq!(dib(124, ALPHA, 0x8003_0201).pixels().unwrap(), drawn);
    let opaque = [[3, 2, 1, 255], [6, 5, 4, 255]];
    assert_eq!(dib(124, ALPHA, 0x0003_0201).pixels().unwrap(), opaque);
    assert_eq!(dib(124, 0, 0x8003_0201).pixels().unwrap(), opaque);
    assert_eq!(dib(40, 0, 0x8003_0201).pixels().unwrap(), opaque);
}

#[test]
fn a_short_header_with_its_masks_twice_is_left_for_the_long_one() {
    let mut after = words(&RGB);
    after.extend(words(&RGB));
    after.extend(words(&[1]));
    let dib = Dib {
        compression: 3,
        after,
        ..Dib::default()
    };
    assert_eq!(dib.pixels(), None);
}
