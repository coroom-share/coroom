use coroom_codec::picture::{Format, PictureError, decode, prepare, prepare_rgba, probe};

use super::files::{chunk, jpeg, png, png_with, segment};
use super::samples::{flat, noise};

const MAX_BYTES: usize = 2 * 1024 * 1024;

fn header(width: u32, height: u32, rest: [u8; 5]) -> Vec<u8> {
    let sizes = [width.to_be_bytes(), height.to_be_bytes()].concat();
    let ihdr = chunk(b"IHDR", &[&sizes[..], &rest].concat());
    [b"\x89PNG\r\n\x1a\n".to_vec(), ihdr].concat()
}

#[test]
fn a_header_that_claims_a_huge_picture_is_refused() {
    for (width, height) in [(60_000, 60_000), (u32::MAX, u32::MAX), (12_001, 10)] {
        let bytes = [header(width, height, [8, 2, 0, 0, 0]), vec![0; 64]].concat();
        assert_eq!(prepare(&bytes), Err(PictureError::TooLarge));
        assert_eq!(probe(&bytes), Err(PictureError::TooLarge));
        assert_eq!(decode(&bytes, None), Err(PictureError::TooLarge));
    }
}

#[test]
fn received_pictures_keep_to_the_wire_limits() {
    let inside = header(2048, 2048, [8, 6, 0, 0, 0]);
    assert_eq!(probe(&inside), Ok((Format::Png, 2048, 2048)));
    for (width, height) in [(2049, 2048), (8193, 1), (1, 8193)] {
        let bytes = header(width, height, [8, 6, 0, 0, 0]);
        assert_eq!(
            probe(&bytes),
            Err(PictureError::TooLarge),
            "{width}x{height}"
        );
    }
    for (width, height) in [(0, 5), (5, 0), (0, 0)] {
        let bytes = header(width, height, [8, 6, 0, 0, 0]);
        assert_eq!(probe(&bytes), Err(PictureError::Corrupt));
        assert!(prepare(&bytes).is_err());
    }
    let heavy = png_with(
        png(&flat(8, 8, [1, 2, 3, 255])),
        &[chunk(b"prVt", &vec![0; MAX_BYTES])],
    );
    assert_eq!(probe(&heavy), Err(PictureError::TooLarge));
}

#[test]
fn received_pictures_are_only_what_prepare_writes() {
    for rest in [
        [16, 2, 0, 0, 0],
        [8, 0, 0, 0, 0],
        [8, 3, 0, 0, 0],
        [8, 2, 0, 0, 1],
    ] {
        assert_eq!(probe(&header(8, 8, rest)), Err(PictureError::Unsupported));
    }
    let frame = |marker| segment(marker, &[8, 0, 9, 0, 7, 3, 1, 0x11, 0]);
    let file = |marker| [vec![0xff, 0xd8], frame(marker)].concat();
    assert_eq!(probe(&file(0xc0)), Ok((Format::Jpeg, 7, 9)));
    for progressive in [0xc1, 0xc2, 0xc9, 0xca] {
        assert_eq!(probe(&file(progressive)), Err(PictureError::Unsupported));
    }
    for other in [&b"BM"[..], b"RIFF\0\0\0\0WEBPVP8 ", b"<svg/>", b""] {
        assert_eq!(probe(other), Err(PictureError::Unsupported));
        assert!(prepare(other).is_err());
    }
}

#[test]
fn a_source_over_forty_megabytes_is_refused() {
    let mut source = jpeg(&flat(8, 8, [1, 2, 3, 255]));
    source.resize(40 * 1024 * 1024 + 1, 0);
    assert_eq!(prepare(&source), Err(PictureError::TooLarge));
    source.pop();
    assert!(prepare(&source).is_ok());
}

#[test]
fn long_pictures_shrink_to_the_side_limit_and_small_ones_never_grow() {
    let grey = |width, height| flat(width, height, [90, 90, 90, 255]);
    for (source, expected) in [
        ((12_000, 12), (8192, 8)),
        ((1, 12_000), (1, 8192)),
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

fn assert_noise_fits(side: u32, opaque: bool, format: Format) {
    let sample = noise(side, side, opaque);
    let picture = prepare_rgba(side, side, &sample.rgba).expect("a picture");
    assert_eq!(picture.format, format);
    assert!(picture.bytes.len() <= MAX_BYTES, "{}", picture.bytes.len());
    assert!(picture.width == picture.height && u32::from(picture.width) < side);
    assert!(picture.width >= 512, "{}", picture.width);
    assert!(decode(&picture.bytes, Some(64)).is_ok());
}

#[test]
fn the_noisiest_opaque_picture_still_fits() {
    assert_noise_fits(1536, true, Format::Jpeg);
}

#[test]
fn the_noisiest_transparent_picture_still_fits() {
    assert_noise_fits(760, false, Format::Png);
}
