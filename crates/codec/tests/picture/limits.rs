use std::sync::Arc;

use coroom_codec::picture::{
    Format, PictureError, Player, SOURCE_MAX_BYTES, decode, prepare, prepare_rgba, probe,
};

use super::files::{chunk, jpeg, png, png_with, reframed};
use super::gifs::{Animation, comment, frame, literal};
use super::samples::{flat, noise};

const STILL_MAX_BYTES: usize = 2 * 1024 * 1024;

const GIF_MAX_BYTES: usize = 8 * 1024 * 1024;

fn claims(width: u32, height: u32, rest: [u8; 5]) -> Vec<u8> {
    let sizes = [width.to_be_bytes(), height.to_be_bytes()].concat();
    let header = chunk(b"IHDR", &[&sizes[..], &rest].concat());
    let end = [chunk(b"IDAT", &[0; 8]), chunk(b"IEND", b"")].concat();
    [b"\x89PNG\r\n\x1a\n".to_vec(), header, end].concat()
}

#[test]
fn a_header_that_claims_a_huge_picture_is_refused() {
    for (width, height) in [(60_000, 60_000), (u32::MAX, u32::MAX), (20_001, 10)] {
        let bytes = claims(width, height, [8, 2, 0, 0, 0]);
        assert_eq!(prepare(&bytes), Err(PictureError::TooLarge));
        assert_eq!(probe(&bytes), Err(PictureError::TooLarge));
        assert_eq!(decode(&bytes, None), Err(PictureError::TooLarge));
    }
}

#[test]
fn a_source_that_needs_too_much_memory_is_refused() {
    let deep = claims(12_000, 12_000, [16, 6, 0, 0, 0]);
    assert_eq!(prepare(&deep), Err(PictureError::TooLarge));
    let small = jpeg(&flat(8, 8, [1, 2, 3, 255]));
    let progressive = reframed(small, 0xc2, (12_000, 12_000));
    assert_eq!(prepare(&progressive), Err(PictureError::TooLarge));
}

#[test]
fn received_stills_keep_to_the_wire_limits() {
    let rgba = |width, height| claims(width, height, [8, 6, 0, 0, 0]);
    assert_eq!(probe(&rgba(2048, 2048)), Ok((Format::Png, 2048, 2048)));
    assert_eq!(probe(&rgba(8192, 512)), Ok((Format::Png, 8192, 512)));
    for (width, height) in [(2049, 2048), (8193, 1), (1, 8193)] {
        assert_eq!(probe(&rgba(width, height)), Err(PictureError::TooLarge));
    }
    for (width, height) in [(0, 5), (5, 0), (0, 0)] {
        assert_eq!(probe(&rgba(width, height)), Err(PictureError::Corrupt));
        assert!(prepare(&rgba(width, height)).is_err());
    }
    let small = png(&flat(8, 8, [1, 2, 3, 255]));
    let filling = STILL_MAX_BYTES - small.len() - 12;
    let padded = |length| png_with(small.clone(), &[chunk(b"IDAT", &vec![0; length])]);
    assert_eq!(probe(&padded(filling)), Ok((Format::Png, 8, 8)));
    assert_eq!(probe(&padded(filling + 1)), Err(PictureError::TooLarge));
}

#[test]
fn animations_keep_to_eight_megabytes() {
    let bands = |count: usize, last: u16| {
        let mut frames = vec![literal((0, 0), (2048, 1000)); count];
        frames.push(literal((0, 0), (2048, last)));
        Animation::new(2048, 1000, frames).packed()
    };
    let (inside, outside) = (bands(4, 45), bands(4, 65));
    assert!(inside.len() <= GIF_MAX_BYTES && inside.len() > GIF_MAX_BYTES - 40_000);
    assert!(outside.len() > GIF_MAX_BYTES && outside.len() < GIF_MAX_BYTES + 40_000);
    let picture = prepare(&inside).unwrap();
    assert_eq!(picture.format, Format::Gif);
    assert_eq!(picture.bytes.len(), inside.len());
    assert_eq!(prepare(&outside), Err(PictureError::TooLarge));
    assert_eq!(probe(&outside), Err(PictureError::TooLarge));

    let dots = vec![frame(1, (0, 0), (4, 4), 4); 2];
    let before = vec![comment(&[7; 200]); GIF_MAX_BYTES / 200];
    let padded = Animation {
        before,
        ..Animation::new(4, 4, dots)
    }
    .bytes();
    assert_eq!(probe(&padded), Err(PictureError::TooLarge));
    let opened = Player::open(Arc::new(padded), None);
    assert_eq!(opened.unwrap_err(), PictureError::TooLarge);
}

#[test]
fn a_source_over_forty_megabytes_is_refused() {
    let mut source = jpeg(&flat(8, 8, [1, 2, 3, 255]));
    source.resize(SOURCE_MAX_BYTES + 1, 0);
    assert_eq!(prepare(&source), Err(PictureError::TooLarge));
    source.pop();
    assert!(prepare(&source).is_ok());
}

#[test]
fn long_pictures_shrink_to_the_side_limit_and_small_ones_never_grow() {
    let grey = |width, height| flat(width, height, [90, 90, 90, 255]);
    for (source, expected) in [
        ((20_000, 12), (8192, 5)),
        ((1, 16_000), (1, 8192)),
        ((8192, 2), (8192, 2)),
        ((3, 2), (3, 2)),
        ((1, 1), (1, 1)),
    ] {
        let sample = grey(source.0, source.1);
        let picture = prepare_rgba(source.0, source.1, &sample.rgba).unwrap();
        let size = (u32::from(picture.width), u32::from(picture.height));
        assert_eq!(size, expected);
        let pixels = decode(&picture.bytes, None).unwrap();
        assert!(pixels.rgba == grey(size.0, size.1).rgba, "{source:?}");
    }
}

#[test]
fn the_noisiest_picture_shrinks_only_as_much_as_it_must() {
    for (side, opaque, format, width) in [
        (1536, true, Format::Jpeg, 1391),
        (760, false, Format::Png, 684),
    ] {
        let sample = noise(side, side, opaque);
        let picture = prepare_rgba(side, side, &sample.rgba).unwrap();
        assert_eq!(picture.format, format);
        assert_eq!(picture.width, picture.height);
        assert!(picture.width.abs_diff(width) < 30, "{} px", picture.width);
        let bytes = picture.bytes.len();
        assert!((STILL_MAX_BYTES * 7 / 10..=STILL_MAX_BYTES).contains(&bytes));
        assert!(decode(&picture.bytes, Some(64)).is_ok());
    }
}
