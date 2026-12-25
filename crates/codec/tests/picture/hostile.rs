use std::sync::Arc;

use coroom_codec::picture::{Format, Player, decode, prepare, preview_rgba, probe};
use gif::{DisposalMethod, Frame};

use super::files::{exif, jpeg, jpeg_with, png, segment, webp};
use super::gifs::{Animation, comment, frame};
use super::odd_jpegs::OddJpegs;
use super::samples::{hash, logo, photo};

fn try_everything(bytes: &[u8]) {
    if let Ok(picture) = prepare(bytes) {
        assert_eq!(
            probe(&picture.bytes),
            Ok((picture.format, picture.width, picture.height))
        );
        preview_rgba(&picture.preview, 32);
    }
    let header = probe(bytes);
    if let Ok(pixels) = decode(bytes, Some(20)) {
        let (_, width, height) = header.expect("a decoded picture has a valid header");
        assert!(pixels.width <= u32::from(width).min(20));
        assert!(pixels.height <= u32::from(height).min(20));
        assert_eq!(pixels.rgba.len() as u32, pixels.width * pixels.height * 4);
    }
    if let Ok(mut player) = Player::open(Arc::new(bytes.to_vec()), None) {
        let (_, width, height) = header.expect("a playable animation has a valid header");
        for shown in (0..6).map_while(|_| player.next_frame().ok()) {
            let size = (u32::from(width), u32::from(height));
            assert_eq!((shown.pixels.width, shown.pixels.height), size);
        }
    }
}

fn animation() -> Vec<u8> {
    let patch = Frame {
        transparent: Some(1),
        dispose: DisposalMethod::Previous,
        interlaced: true,
        palette: Some(vec![9; 12]),
        ..frame(2, (3, 2), (9, 8), 4)
    };
    let frames = vec![
        frame(1, (0, 0), (14, 11), 8),
        patch,
        frame(3, (1, 1), (5, 5), 8),
    ];
    let before = vec![comment(b"hello")];
    Animation {
        before,
        ..Animation::new(14, 11, frames)
    }
    .bytes()
}

#[test]
fn damaged_files_never_panic() {
    let photo = photo(24, 17);
    let files = [
        png(&logo(12)),
        png(&photo),
        jpeg_with(jpeg(&photo), &[segment(0xe1, &exif(6))]),
        webp(&photo),
        animation(),
    ];
    for file in files {
        for cut in (0..file.len()).step_by(7) {
            try_everything(&file[..cut]);
        }
        for round in 0..400 {
            let mut damaged = file.clone();
            for change in 0..1 + round % 4 {
                let at = hash(round, change) as usize % damaged.len();
                damaged[at] = hash(change, round) as u8;
            }
            try_everything(&damaged);
        }
    }
}

#[test]
fn oddly_built_jpegs_never_panic() {
    let mut odd = OddJpegs::new(7);
    for _ in 0..1500 {
        try_everything(&odd.next());
    }
}

#[test]
fn a_short_photo_with_a_large_header_stays_cheap() {
    let mut file = jpeg(&photo(16, 16));
    let frame = file
        .windows(2)
        .position(|pair| pair == [0xff, 0xc0])
        .unwrap();
    file[frame + 5..frame + 9].copy_from_slice(&[8, 0, 8, 0]);
    assert_eq!(probe(&file), Ok((Format::Jpeg, 2048, 2048)));
    if let Ok(pixels) = decode(&file, None) {
        assert_eq!(pixels.rgba.len(), 2048 * 2048 * 4);
    }
}

#[test]
fn two_frame_headers_do_not_fool_the_limits() {
    let file = jpeg(&photo(16, 16));
    let frame = file
        .windows(2)
        .position(|pair| pair == [0xff, 0xc0])
        .unwrap();
    let mut second = file[frame..frame + 19].to_vec();
    second[5..9].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
    let mut doubled = file.clone();
    doubled.splice(frame + 19..frame + 19, second);
    assert_eq!(probe(&doubled), Ok((Format::Jpeg, 16, 16)));
    if let Ok(pixels) = decode(&doubled, None) {
        assert_eq!((pixels.width, pixels.height), (16, 16));
    }
}
