use coroom_codec::picture::{
    Format, Picture, PictureError, decode, prepare, prepare_rgba, prepare_within, probe,
};

use super::files::{jpeg, png, reframed, webp};
use super::gifs::{Animation, frame};
use super::samples::{Sample, corners, hash, logo, noise, photo};

fn prepared(sample: &Sample) -> Picture {
    let picture = prepare_rgba(sample.width, sample.height, &sample.rgba).expect("prepared");
    let header = (picture.format, picture.width, picture.height);
    assert_eq!(probe(&picture.bytes), Ok(header));
    picture
}

#[test]
fn a_large_cut_out_comes_down_to_the_budget_without_hidden_colours() {
    let picture = prepared(&logo(2600));
    assert_eq!((picture.width, picture.height), (2048, 2048));
    let shown = decode(&picture.bytes, None).unwrap();
    let (pixels, _) = shown.rgba.as_chunks::<4>();
    assert!(pixels.iter().any(|pixel| pixel[3] == 0));
    assert!(pixels.iter().all(|pixel| pixel[3] > 3 || pixel == &[0; 4]));
}

#[test]
fn scaling_down_keeps_edges_crisp() {
    let (dark, light) = ([64; 3], [192; 3]);
    let step = corners(16_384, 8, [dark, light, dark, light]);
    let shown = decode(&prepared(&step).bytes, None).unwrap();
    let reds = || shown.rgba.iter().step_by(4);
    assert_eq!((shown.width, shown.height), (8192, 4));
    assert!(reds().any(|&red| red < 64) && reds().any(|&red| red > 192));
}

#[test]
fn a_fifth_of_clear_pixels_decides_between_size_and_transparency() {
    for (rows, format) in [(170, Format::Jpeg), (230, Format::Png)] {
        let mut sample = noise(1000, 1000, true);
        sample.rgba[..rows * 4000].fill(0);
        let picture = prepared(&sample);
        assert_eq!(picture.format, format, "{rows} clear rows of 1000");
        assert_eq!(picture.width == 1000, format == Format::Jpeg);
    }
}

#[test]
fn a_png_never_wins_over_two_megabytes() {
    let mut sample = noise(1100, 1340, true);
    let (pixels, _) = sample.rgba.as_chunks_mut::<4>();
    for (at, pixel) in (0..).zip(&mut pixels[1100 * 640..]) {
        *pixel = if hash(at, 3).is_multiple_of(2) {
            [0, 0, 0, 255]
        } else {
            [255; 4]
        };
    }
    let picture = prepared(&sample);
    let bytes = picture.bytes.len();
    assert_eq!((picture.format, picture.width), (Format::Jpeg, 1100));
    assert!(
        bytes * 5 / 4 > 2_400_000,
        "{bytes} bytes leave no room to win"
    );
}

#[test]
fn a_caller_can_ask_for_less_than_the_largest_source() {
    let sample = photo(100, 80);
    let only = Animation::new(100, 80, vec![frame(1, (0, 0), (100, 80), 16)]).bytes();
    for source in [png(&sample), jpeg(&sample), webp(&sample), only] {
        assert_eq!(prepare_within(&source, 7999), Err(PictureError::TooLarge));
        assert_eq!(prepare_within(&source, 8000), prepare(&source));
    }
    let moving = Animation::new(100, 80, vec![frame(1, (0, 0), (100, 80), 16); 2]).bytes();
    assert_eq!(prepare_within(&moving, 1), prepare(&moving));
    let claimed = reframed(jpeg(&sample), 0xc0, (6000, 5000));
    let refused = prepare_within(&claimed, 29_999_999);
    assert_eq!(refused, Err(PictureError::TooLarge));
    let largest = reframed(jpeg(&sample), 0xc0, (13_000, 12_000));
    let refused = prepare_within(&largest, u32::MAX);
    assert_eq!(refused, Err(PictureError::TooLarge));
}
