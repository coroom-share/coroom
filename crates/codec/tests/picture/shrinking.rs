use coroom_codec::picture::{Format, Picture, decode, prepare_rgba, probe};

use super::samples::{Sample, corners, hash, logo, noise};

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
