use coroom_codec::picture::{Format, PictureError, decode, prepare, prepare_rgba, probe};

use super::files::{jpeg, png, webp};
use super::samples::{difference, flat, gradient, interface, logo, photo};

#[test]
fn captures_and_drawings_stay_identical_in_png() {
    for sample in [interface(480, 270), gradient(480, 270)] {
        for source in [png(&sample), webp(&sample)] {
            let picture = prepare(&source).unwrap();
            assert_eq!(picture.format, Format::Png);
            assert_eq!((picture.width, picture.height), (480, 270));
            let pixels = decode(&picture.bytes, None).unwrap();
            assert_eq!((pixels.width, pixels.height), (480, 270));
            assert!(pixels.rgba == sample.rgba, "pixels changed");
        }
    }
}

#[test]
fn the_filter_that_suits_the_picture_is_kept() {
    let smooth = prepare(&png(&gradient(480, 270))).unwrap();
    assert!(smooth.bytes.len() < 12_000, "{} bytes", smooth.bytes.len());
    let written = prepare(&png(&interface(480, 270))).unwrap();
    assert!(
        written.bytes.len() < 12_000,
        "{} bytes",
        written.bytes.len()
    );
}

#[test]
fn photos_go_out_as_jpeg_close_to_the_source() {
    let sample = photo(480, 270);
    for source in [png(&sample), jpeg(&sample)] {
        let picture = prepare(&source).unwrap();
        assert_eq!(picture.format, Format::Jpeg);
        let pixels = decode(&picture.bytes, None).unwrap();
        let error = difference(&pixels.rgba, &sample.rgba);
        assert!(error < 4.0, "mean difference {error}");
    }
}

#[test]
fn the_header_agrees_with_the_picture() {
    for sample in [
        interface(300, 200),
        photo(300, 200),
        logo(100),
        flat(1, 1, [9, 9, 9, 255]),
    ] {
        let picture = prepare(&png(&sample)).unwrap();
        assert_eq!(
            probe(&picture.bytes),
            Ok((picture.format, picture.width, picture.height))
        );
        let pixels = decode(&picture.bytes, None).unwrap();
        assert_eq!(pixels.width, u32::from(picture.width));
        assert_eq!(pixels.height, u32::from(picture.height));
    }
}

#[test]
fn transparency_survives_only_when_a_pixel_uses_it() {
    let see_through = logo(120);
    let picture = prepare(&png(&see_through)).unwrap();
    assert_eq!(picture.format, Format::Png);
    let pixels = decode(&picture.bytes, None).unwrap();
    let (kept, _) = pixels.rgba.as_chunks::<4>();
    let (source, _) = see_through.rgba.as_chunks::<4>();
    for (kept, source) in kept.iter().zip(source) {
        let expected = if source[3] == 0 { &[0; 4] } else { source };
        assert_eq!(kept, expected);
    }
    let opaque = prepare(&png(&interface(120, 120))).unwrap();
    assert_eq!(opaque.bytes[25], 2, "an opaque picture is stored as RGB");
    assert_eq!(
        picture.bytes[25], 6,
        "a transparent picture is stored as RGBA"
    );
}

#[test]
fn erased_pixels_do_not_keep_their_old_colour() {
    let mut sample = flat(64, 64, [200, 30, 30, 255]);
    let (pixels, _) = sample.rgba.as_chunks_mut::<4>();
    for pixel in &mut pixels[..1024] {
        pixel[3] = 0;
    }
    let picture = prepare_rgba(64, 64, &sample.rgba).unwrap();
    let decoded = decode(&picture.bytes, None).unwrap();
    assert!(decoded.rgba[..4096].iter().all(|&value| value == 0));
}

#[test]
fn clipboard_pixels_give_the_same_picture_as_a_file() {
    for sample in [interface(200, 120), photo(200, 120), logo(90)] {
        let from_pixels = prepare_rgba(sample.width, sample.height, &sample.rgba);
        assert_eq!(from_pixels, prepare(&png(&sample)));
    }
}

#[test]
fn clipboard_pixels_with_a_wrong_size_are_refused() {
    let rgba = [0; 64];
    for (width, height) in [(4, 5), (3, 4), (0, 0), (0, 4), (4, 0), (16, 0)] {
        assert_eq!(
            prepare_rgba(width, height, &rgba),
            Err(PictureError::Corrupt)
        );
    }
    for (width, height) in [(u32::MAX, u32::MAX), (12_001, 1), (1, u32::MAX)] {
        assert_eq!(
            prepare_rgba(width, height, &rgba),
            Err(PictureError::TooLarge)
        );
    }
}

#[test]
fn a_thumbnail_is_scaled_down_and_never_up() {
    let picture = prepare(&png(&photo(400, 200))).unwrap();
    for (side, expected) in [
        (Some(100), (100, 50)),
        (Some(400), (400, 200)),
        (Some(5000), (400, 200)),
        (Some(1), (1, 1)),
        (Some(0), (1, 1)),
        (None, (400, 200)),
    ] {
        let pixels = decode(&picture.bytes, side).unwrap();
        assert_eq!((pixels.width, pixels.height), expected, "{side:?}");
        assert_eq!(pixels.rgba.len(), (expected.0 * expected.1 * 4) as usize);
    }
}

#[test]
fn a_four_megapixel_photo_is_ready_in_time() {
    let source = png(&photo(2048, 2048));
    let start = std::time::Instant::now();
    let picture = prepare(&source).unwrap();
    let elapsed = start.elapsed();
    println!("4 Mi pixels ready in {elapsed:?}");
    assert_eq!((picture.width, picture.height), (2048, 2048));
    let most = if cfg!(debug_assertions) { 6000 } else { 1500 };
    coroom_testkit::timing_assert!(elapsed.as_millis() < most, "photo ready in {elapsed:?}");
}
