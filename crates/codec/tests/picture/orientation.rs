use coroom_codec::picture::{decode, prepare};

use super::files::{chunk, exif, jpeg, jpeg_with, png, png_with, segment, tiff};
use super::samples::{Sample, corners};

const RED: [u8; 3] = [220, 30, 30];
const GREEN: [u8; 3] = [30, 200, 40];
const BLUE: [u8; 3] = [30, 60, 210];
const WHITE: [u8; 3] = [240, 240, 240];

fn shown(source: &[u8]) -> (u32, u32, [[u8; 3]; 4]) {
    let pixels = decode(&prepare(source).expect("prepared").bytes, None).expect("decoded");
    let sample = Sample {
        width: pixels.width,
        height: pixels.height,
        rgba: pixels.rgba,
    };
    let (right, bottom) = (sample.width - 4, sample.height - 4);
    let colours = [(4, 4), (right, 4), (4, bottom), (right, bottom)].map(|(x, y)| {
        let [r, g, b, _] = sample.at(x, y);
        *[RED, GREEN, BLUE, WHITE]
            .iter()
            .min_by_key(|known| {
                let far = |a: u8, b: u8| u32::from(a.abs_diff(b));
                far(known[0], r) + far(known[1], g) + far(known[2], b)
            })
            .expect("a colour")
    });
    (sample.width, sample.height, colours)
}

#[test]
fn every_exif_orientation_is_applied() {
    let sample = corners(64, 32, [RED, GREEN, BLUE, WHITE]);
    let cases = [
        (1, (64, 32), [RED, GREEN, BLUE, WHITE]),
        (2, (64, 32), [GREEN, RED, WHITE, BLUE]),
        (3, (64, 32), [WHITE, BLUE, GREEN, RED]),
        (4, (64, 32), [BLUE, WHITE, RED, GREEN]),
        (5, (32, 64), [RED, BLUE, GREEN, WHITE]),
        (6, (32, 64), [BLUE, RED, WHITE, GREEN]),
        (7, (32, 64), [WHITE, GREEN, BLUE, RED]),
        (8, (32, 64), [GREEN, WHITE, RED, BLUE]),
        (9, (64, 32), [RED, GREEN, BLUE, WHITE]),
    ];
    for (orientation, (width, height), colours) in cases {
        let photo = jpeg_with(jpeg(&sample), &[segment(0xe1, &exif(orientation))]);
        let capture = png_with(png(&sample), &[chunk(b"eXIf", &tiff(orientation))]);
        for source in [photo, capture] {
            assert_eq!(
                shown(&source),
                (width, height, colours),
                "orientation {orientation}"
            );
        }
    }
}

#[test]
fn a_large_turned_photo_is_scaled_and_turned() {
    let sample = corners(2600, 1700, [RED, GREEN, BLUE, WHITE]);
    let source = jpeg_with(jpeg(&sample), &[segment(0xe1, &exif(6))]);
    let (width, height, colours) = shown(&source);
    assert_eq!((width, height), (1656, 2532));
    assert!(width * height <= 4 * 1024 * 1024);
    assert_eq!(colours, [BLUE, RED, WHITE, GREEN]);
}
