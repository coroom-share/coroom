use image::ImageFormat;

use super::super::device::TEXT;
use super::super::fetch::PIXELS;
use super::bench::{Bench, wait};
use super::{picture, uri};
use crate::clip::Offered;

#[test]
fn nothing_copied_gives_nothing() {
    let bench = Bench::start();
    assert_eq!(bench.shared().pictures(), []);
}

#[test]
fn a_new_copy_lets_go_of_the_old_one() {
    let bench = Bench::start();
    bench.select(vec![("image/png", None)]);
    bench.select(vec![("image/gif", None)]);
    bench.until(|fake| fake.said == ["destroy"]);
}

#[test]
fn a_cleared_clipboard_is_empty_again() {
    let bench = Bench::start();
    bench.select(vec![("text/plain", Some(b"old".to_vec()))]);
    bench.ask(|fake| fake.device().selection(None));
    wait(|| bench.shared().read_text().is_none());
}

#[test]
fn an_image_over_the_limit_comes_last_and_says_so() {
    let bench = Bench::start();
    let large = |format| {
        let mut bytes = picture(format);
        bytes.resize(PIXELS + 1_000_000, 0);
        Some(bytes)
    };
    for format in [ImageFormat::Png, ImageFormat::Bmp] {
        bench.select(vec![("image/png", large(format))]);
        let [Offered::Encoded(cut)] = &bench.shared().pictures()[..] else {
            panic!("a large {format:?} was lost");
        };
        assert!(cut.len() > PIXELS);
    }
    let jpeg = b"\xff\xd8\xff\xe0".to_vec();
    bench.select(vec![
        ("image/png", large(ImageFormat::Png)),
        ("image/jpeg", Some(jpeg.clone())),
    ]);
    assert_eq!(bench.shared().pictures(), [Offered::Encoded(jpeg)]);
}

#[test]
fn the_best_kind_wins_whatever_the_order() {
    let bench = Bench::start();
    let (jpeg, png, gif) = (
        b"\xff\xd8\xff\xe0".to_vec(),
        picture(ImageFormat::Png),
        b"GIF89a".to_vec(),
    );
    bench.select(vec![
        ("image/jpeg", Some(jpeg)),
        ("image/png", Some(png)),
        ("image/gif", Some(gif.clone())),
    ]);
    assert_eq!(bench.shared().pictures(), [Offered::Encoded(gif)]);
    assert_eq!(bench.said(), ["receive image/gif"]);
}

#[test]
fn the_original_file_wins_over_its_conversions() {
    let bench = Bench::start();
    let original = picture(ImageFormat::WebP);
    bench.select(vec![
        ("image/png", Some(picture(ImageFormat::Png))),
        (
            "application/octet-stream;name=\"clip.webp\"",
            Some(original.clone()),
        ),
    ]);
    assert_eq!(bench.shared().pictures(), [Offered::Encoded(original)]);
}

#[test]
fn an_empty_or_false_kind_leaves_room_for_the_next() {
    let bench = Bench::start();
    let png = picture(ImageFormat::Png);
    bench.select(vec![
        ("application/octet-stream", Some(b"not an image".to_vec())),
        ("image/gif", Some(Vec::new())),
        ("image/png", Some(png.clone())),
    ]);
    assert_eq!(bench.shared().pictures(), [Offered::Encoded(png)]);
}

#[test]
fn a_kind_with_an_endless_name_is_passed_over() {
    let bench = Bench::start();
    let png = picture(ImageFormat::Png);
    let endless = format!("application/octet-stream;name={}", "x".repeat(3_000));
    bench.ask({
        let png = png.clone();
        let webp = Some(picture(ImageFormat::WebP));
        move |fake| fake.select(vec![(endless.leak(), webp), ("image/png", Some(png))])
    });
    wait(|| !bench.shared().pictures().is_empty());
    assert_eq!(bench.shared().pictures(), [Offered::Encoded(png)]);
}

#[test]
fn a_bitmap_under_another_name_becomes_pixels() {
    let bench = Bench::start();
    bench.select(vec![("image/png", Some(picture(ImageFormat::Bmp)))]);
    let pixels = Offered::Rgba {
        width: 2,
        height: 1,
        data: [10, 20, 30, 255].repeat(2),
    };
    assert_eq!(bench.shared().pictures(), [pixels]);
}

#[test]
fn a_small_bitmap_that_claims_millions_of_pixels_is_refused() {
    let bench = Bench::start();
    let mut bomb = b"BM".to_vec();
    bomb.extend([60, 0, 58, 40].map(u32::to_le_bytes).concat());
    bomb.extend([65_535, 2_730].map(u32::to_le_bytes).concat());
    bomb.extend([1u16, 8].map(u16::to_le_bytes).concat());
    bomb.extend([1u32, 2, 0, 0, 1, 1].map(u32::to_le_bytes).concat());
    bomb.extend([0, 0, 0, 0, 0, 1]);
    bench.select(vec![("image/bmp", Some(bomb))]);
    assert_eq!(bench.shared().pictures(), []);
}

#[test]
fn copied_files_stay_files() {
    let bench = Bench::start();
    let folder = tempfile::tempdir().expect("folder");
    let (photo, notes) = (folder.path().join("photo.png"), folder.path().join("a.txt"));
    std::fs::write(&photo, picture(ImageFormat::Png)).expect("photo");
    std::fs::write(&notes, "notes").expect("notes");
    let both = format!("# copied\r\n{}{}", uri(&notes), uri(&photo)).into_bytes();
    bench.select(vec![
        ("text/plain", Some(b"/photo.png".to_vec())),
        ("text/uri-list", Some(both)),
    ]);
    let files = [Offered::File(notes.clone()), Offered::File(photo)];
    assert_eq!(bench.shared().pictures(), files);

    bench.select(vec![
        ("application/vnd.portal.filetransfer", None),
        ("text/uri-list", Some(uri(&notes).into_bytes())),
        ("text/plain", Some(b"/a.txt".to_vec())),
    ]);
    bench.said();
    assert_eq!(bench.shared().pictures(), [], "no image among the files");
    assert_eq!(bench.said(), ["receive text/uri-list"]);
}

#[test]
fn a_web_address_is_never_fetched() {
    let bench = Bench::start();
    let png = picture(ImageFormat::Png);
    let address = b"https://coroom.example.com/photo.png\r\n".to_vec();
    bench.select(vec![
        ("text/uri-list", Some(address)),
        ("image/png", Some(png.clone())),
    ]);
    assert_eq!(bench.shared().pictures(), [Offered::Encoded(png)]);
}

#[test]
fn text_wins_over_its_picture() {
    let bench = Bench::start();
    bench.select(vec![
        ("image/png", Some(picture(ImageFormat::Png))),
        ("text/plain;charset=utf-8", Some("12\r\n34\r5".into())),
    ]);
    assert_eq!(bench.shared().pictures(), []);
    assert_eq!(bench.shared().read_text().as_deref(), Some("12\n34\n5"));
}

#[test]
fn endless_text_is_cut_before_it_reaches_a_field() {
    let bench = Bench::start();
    let lines = "\n".repeat(1_000_000).into_bytes();
    bench.select(vec![("text/plain", Some(lines))]);
    let text = bench.shared().read_text().expect("text");
    assert_eq!(text.len(), TEXT);
}
