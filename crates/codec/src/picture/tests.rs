use std::borrow::Cow;
use std::time::Duration;

use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};

use super::encode::{FILTERED, PLAIN, Refused, png};
use super::limits::{MAX_SIDE, STILL_MAX_PIXELS};
use super::player::delay;
use super::raster::{Raster, fit};
use super::scale::{BLURRED, SHARP, SOFT, resize};
use super::sink::WhenFull;

fn raster(
    width: u32,
    height: u32,
    alpha: bool,
    pixel: impl Fn(u32, u32) -> [u8; 4],
) -> Raster<'static> {
    let kept = if alpha { 4 } else { 3 };
    let data = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| pixel(x, y).into_iter().take(kept))
        .collect();
    Raster {
        width,
        height,
        alpha,
        data: Cow::Owned(data),
    }
}

fn texture(x: u32, y: u32) -> [u8; 4] {
    let mixed = (x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77)).rotate_left(13);
    let [grain, ..] = mixed.to_le_bytes();
    [(x * 3) as u8, (y * 5) as u8, grain, 255]
}

#[test]
fn the_size_keeps_the_shape_inside_both_limits() {
    let limited = |width, height| fit(width, height, STILL_MAX_PIXELS, MAX_SIDE);
    assert_eq!(limited(1, 1), (1, 1));
    assert_eq!(limited(2048, 2048), (2048, 2048));
    assert_eq!(limited(4032, 3024), (2364, 1773));
    assert_eq!(limited(12_000, 100), (8192, 68));
    assert_eq!(limited(12_000, 1), (8192, 1));
    assert_eq!(limited(12_000, 17), (8192, 12));
    assert_eq!(fit(1000, 999, u32::MAX, 16), (16, 16));
    assert_eq!(fit(1000, 120, u32::MAX, 16), (16, 2));
    for width in (1..12_000).step_by(397) {
        for height in (1..12_000).step_by(211) {
            let (w, h) = limited(width, height);
            assert!(w >= 1 && h >= 1 && w <= width && h <= height);
            assert!(w.max(h) <= MAX_SIDE && w * h <= STILL_MAX_PIXELS);
            let share = (f64::from(w) + 1.0) / f64::from(width);
            assert!((f64::from(height) * share - f64::from(h)) > -1.0);
        }
    }
}

#[test]
fn scaling_matches_the_image_crate() {
    let source = raster(97, 61, false, texture);
    let reference = RgbImage::from_raw(97, 61, source.data.to_vec()).unwrap();
    let reference = DynamicImage::ImageRgb8(reference);
    for (kernel, filter) in [
        (SHARP, FilterType::CatmullRom),
        (SOFT, FilterType::Triangle),
    ] {
        for (width, height) in [(48, 30), (96, 60), (13, 9), (1, 1), (97, 20), (150, 122)] {
            let ours = resize(&source, width, height, kernel);
            let theirs = reference.resize_exact(width, height, filter).into_rgb8();
            assert_eq!(ours.data.len(), theirs.as_raw().len());
            let worst = ours.data.iter().zip(theirs.as_raw());
            let worst = worst.map(|(a, b)| a.abs_diff(*b)).max();
            assert!(worst <= Some(1), "{width}x{height} {filter:?}: {worst:?}");
        }
    }
}

#[test]
fn a_flat_colour_stays_flat_at_any_size() {
    for alpha in [false, true] {
        let source = raster(33, 7, alpha, |_, _| [10, 128, 250, 77]);
        for kernel in [SHARP, SOFT, BLURRED] {
            for (width, height) in [(1, 1), (8, 3), (33, 7), (100, 40)] {
                let scaled = resize(&source, width, height, kernel);
                let expected = raster(width, height, alpha, |_, _| [10, 128, 250, 77]);
                assert!(scaled.data == expected.data, "{width}x{height}");
            }
        }
    }
}

#[test]
fn clear_pixels_do_not_bleed_into_their_neighbours() {
    let source = raster(64, 64, true, |x, _| {
        if x < 32 {
            [255, 0, 0, 0]
        } else {
            [0, 0, 255, 255]
        }
    });
    for kernel in [SHARP, SOFT, BLURRED] {
        let scaled = resize(&source, 9, 9, kernel);
        let (pixels, _) = scaled.data.as_chunks::<4>();
        assert!(pixels.iter().any(|pixel| (1..255).contains(&pixel[3])));
        for pixel in pixels {
            let expected = if pixel[3] == 0 { [0; 3] } else { [0, 0, 255] };
            assert_eq!(pixel[..3], expected, "{pixel:?}");
        }
    }
}

#[test]
fn a_png_is_whole_or_refused_at_every_limit() {
    for (method, alpha) in [(PLAIN, false), (FILTERED, true)] {
        let source = raster(40, 30, alpha, texture);
        let Ok(whole) = png(&source, method, usize::MAX, WhenFull::Stop) else {
            panic!("a PNG without a limit");
        };
        for most in 0..whole.len() + 3 {
            for full in [WhenFull::Stop, WhenFull::Count] {
                match png(&source, method, most, full) {
                    Ok(bytes) => assert!(most >= whole.len() && bytes == whole),
                    Err(Refused::Full(share)) => {
                        assert!(most < whole.len());
                        let real = most as f64 / whole.len() as f64;
                        assert!(share >= real - 1e-9 && share <= 1.0);
                        assert!(full == WhenFull::Stop || share <= real + 1e-9);
                    }
                    Err(Refused::Broken) => panic!("limit {most} of {}", whole.len()),
                }
            }
        }
    }
}

#[test]
fn a_frame_lasts_what_it_says_or_what_it_costs_to_show() {
    let ms = Duration::from_millis;
    let largest = 2048 * 1024;
    for (ticks, pixels, cost, expected) in [
        (0, 1, 0, ms(100)),
        (1, 1, 0, ms(100)),
        (2, 800 * 600, 10, ms(20)),
        (2, 800 * 600, 11, ms(22)),
        (4, 1280 * 720, 1, ms(40)),
        (2, largest, 1, Duration::from_micros(83_333)),
        (9, largest, 45, ms(90)),
        (9, largest, 60, ms(120)),
        (u16::MAX, largest, 500, ms(655_350)),
    ] {
        assert_eq!(delay(ticks, pixels, ms(cost)), expected);
    }
}
