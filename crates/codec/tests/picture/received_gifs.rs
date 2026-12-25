use std::sync::Arc;

use coroom_codec::picture::{Format, PictureError, Player, decode, prepare, probe};
use gif::Frame;

use super::animations::varied;
use super::gifs::{Animation, frame};

const FIRST: usize = 13 + 48 + 19;

fn refusal(bytes: &[u8]) -> PictureError {
    let error = probe(bytes).expect_err("a refusal");
    assert_eq!(decode(bytes, None), Err(error));
    let opened = Player::open(Arc::new(bytes.to_vec()), None);
    assert_eq!(opened.expect_err("a refusal"), error);
    error
}

fn two() -> Vec<u8> {
    let shown = [1, 2].map(|seed| frame(seed, (0, 0), (40, 30), 16));
    Animation::new(40, 30, shown.to_vec()).bytes()
}

fn block(label: u8, body: &[u8]) -> Vec<u8> {
    [&[0x21, label, body.len() as u8], body, &[0]].concat()
}

#[test]
fn a_received_gif_holds_nothing_but_its_frames() {
    let good = two();
    assert_eq!(probe(&good), Ok((Format::Gif, 40, 30)));
    assert_eq!(probe(&prepare(&good).unwrap().bytes), probe(&good));
    let find = |from: usize| (from..).find(|&at| good[at..at + 4] == [0x21, 0xf9, 4, 0x04]);
    let second = find(FIRST + 1).unwrap();
    let twice = [&good[..FIRST], &good[FIRST - 19..]].concat();
    assert_eq!(refusal(&twice), PictureError::Unsupported);
    for at in [FIRST - 19, FIRST, second, good.len() - 1] {
        for extra in [
            block(0xfe, b"comment"),
            block(0x01, &[0; 12]),
            block(0xff, b"XMP DataXMP"),
            block(0x7a, b"unknown"),
            block(0xf9, &[0; 4]),
        ] {
            refusal(&[&good[..at], &extra, &good[at..]].concat());
        }
    }
    refusal(&[&good[..], b"more"].concat());
}

#[test]
fn bits_that_mean_nothing_are_refused() {
    let good = two();
    let changed = |at: usize, bits: u8| {
        let mut changed = good.clone();
        changed[at] ^= bits;
        refusal(&changed)
    };
    let picture = FIRST + 8;
    for (at, bits) in [
        (4, 0x0e),
        (10, 0x08),
        (11, 1),
        (12, 49),
        (FIRST + 3, 0x02),
        (FIRST + 3, 0x10),
        (FIRST + 3, 0x80),
        (picture + 9, 0x01),
        (picture + 9, 0x08),
        (picture + 9, 0x20),
    ] {
        assert_eq!(changed(at, bits), PictureError::Unsupported, "{at}");
    }
    for at in [picture + 1, picture + 3] {
        assert_eq!(changed(at, 1), PictureError::Corrupt, "{at}");
    }
}

#[test]
fn codes_come_in_whole_blocks_and_never_many_for_a_pixel() {
    let good = two();
    let start = FIRST + 18;
    assert_eq!(good[start + 1], 255);
    let mut split = good.clone();
    split[start + 1] = 100;
    split.insert(start + 102, 155);
    assert_eq!(refusal(&split), PictureError::Corrupt);
    let clears = |count: usize| {
        let codes = [&[7][..], &vec![0x80; count], &[1, 0x81]].concat();
        let padded = Frame {
            buffer: codes.into(),
            ..frame(1, (0, 0), (1, 1), 2)
        };
        Animation::new(1, 1, vec![padded.clone(), padded]).packed()
    };
    assert!(probe(&clears(15)).is_ok());
    assert_eq!(refusal(&clears(16)), PictureError::Unsupported);
    let rebuilt = prepare(&clears(5000)).unwrap();
    assert!(rebuilt.bytes.len() < 200 && probe(&rebuilt.bytes).is_ok());
}

#[test]
fn a_received_gif_moves() {
    let still = Animation {
        frames: vec![frame(1, (0, 0), (40, 30), 16)],
        ..varied()
    };
    assert_eq!(refusal(&still.bytes()), PictureError::Unsupported);
    let empty = Animation::new(8, 8, Vec::new());
    assert_eq!(refusal(&empty.bytes()), PictureError::Unsupported);
}
