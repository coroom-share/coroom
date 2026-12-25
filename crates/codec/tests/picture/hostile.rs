use std::sync::Arc;

use coroom_codec::picture::{Format, PictureError, Player, decode, prepare, preview_rgba, probe};
use gif::{DisposalMethod, Frame};

use super::files::{chunk, exif, jpeg, jpeg_with, png, png_with, reframed, segment, webp};
use super::gifs::{Animation, comment, frame};
use super::odd_jpegs::{OddJpegs, hidden_frame};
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
        for shown in (0..6).filter_map(|_| player.next_frame().ok()) {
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
    let first = frame(1, (0, 0), (14, 11), 8);
    let last = frame(3, (1, 1), (5, 5), 8);
    let before = vec![comment(b"hello")];
    Animation {
        before,
        ..Animation::new(14, 11, vec![first, patch, last])
    }
    .bytes()
}

#[test]
fn damaged_files_never_panic() {
    let photo = photo(24, 17);
    let files = [
        png(&logo(12)),
        png(&photo),
        jpeg(&photo),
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
fn a_frame_hidden_behind_the_first_one_is_never_decoded() {
    let file = hidden_frame();
    try_everything(&file);
    assert_eq!(probe(&file), Err(PictureError::Unsupported));
}

#[test]
fn a_received_png_holds_nothing_but_its_pixels() {
    let file = png(&photo(16, 16));
    assert!(decode(&file, None).is_ok());
    let extra = [
        b"tEXt", b"iTXt", b"iCCP", b"eXIf", b"acTL", b"PLTE", b"prVt",
    ];
    for name in extra {
        let tagged = png_with(file.clone(), &[chunk(name, b"a\0b")]);
        assert_eq!(probe(&tagged), Err(PictureError::Unsupported));
    }
    let trailing = [&file[..], b"more"].concat();
    assert!(probe(&trailing).is_err());
    assert!((0..file.len()).all(|cut| probe(&file[..cut]).is_err()));
}

#[test]
fn a_received_jpeg_is_one_plain_scan_and_nothing_else() {
    let file = jpeg(&photo(16, 16));
    assert_eq!(probe(&file), Ok((Format::Jpeg, 16, 16)));
    assert!(decode(&file, None).is_ok());
    for marker in [0xe1, 0xe2, 0xed, 0xee, 0xfe, 0xdd] {
        let tagged = jpeg_with(file.clone(), &[segment(marker, &[0, 3])]);
        assert_eq!(probe(&tagged), Err(PictureError::Unsupported));
    }
    let start = &file[..20];
    for (from, to) in [(3, 0xe1), (5, 6), (5, 17), (6, b'j'), (10, 1)] {
        let mut other = file.clone();
        other[from] = to;
        assert!(probe(&other).is_err(), "byte {from}");
    }
    let twice = [start, &file[2..]].concat();
    assert_eq!(probe(&twice), Err(PictureError::Unsupported));
    for frame in [0xc1, 0xc2, 0xc3, 0xc9, 0xca] {
        let other = reframed(file.clone(), frame, (16, 16));
        assert_eq!(probe(&other), Err(PictureError::Unsupported));
    }
    let find = |marker| file.windows(2).position(|pair| pair == [0xff, marker]);
    let place = [0xc0, 0xdb, 0xc4, 0xda].map(|marker| find(marker).unwrap());
    let [frame, tables, codes, scan] = place;
    let changed = |at: usize, value| {
        let mut changed = file.clone();
        changed[at] = value;
        probe(&changed)
    };
    assert_eq!(changed(frame + 11, 0x22), Err(PictureError::Unsupported));
    assert_eq!(changed(tables + 4, 0x10), Err(PictureError::Unsupported));
    assert_eq!(changed(codes + 5, 9), Err(PictureError::Unsupported));
    assert_eq!(changed(scan + 4, 1), Err(PictureError::Unsupported));
    let body = &file[..file.len() - 2];
    let second = [body, &file[scan..]].concat();
    let marked = [body, &[0xff, 0xd0], &file[file.len() - 2..]].concat();
    let trailing = [&file[..], b"more"].concat();
    let doubled = [&file[..frame + 19], &file[frame..]].concat();
    let long = jpeg_with(file.clone(), &[segment(0xe0, &[0; 1000])]);
    for changed in [second, marked, trailing, doubled, long] {
        assert!(probe(&changed).is_err());
    }
    assert!((0..file.len()).all(|cut| probe(&file[..cut]).is_err()));
}

#[test]
fn a_short_photo_with_a_large_header_opens_without_its_missing_rows() {
    let file = reframed(jpeg(&photo(16, 16)), 0xc0, (2048, 2048));
    assert_eq!(probe(&file), Ok((Format::Jpeg, 2048, 2048)));
    let pixels = decode(&file, Some(64)).unwrap();
    assert_eq!((pixels.width, pixels.height), (64, 64));
}

#[test]
fn a_cut_photo_is_prepared_as_far_as_it_goes() {
    let sample = photo(64, 64);
    let file = jpeg(&sample);
    let picture = prepare(&file[..file.len() / 2]).unwrap();
    let pixels = decode(&picture.bytes, None).unwrap();
    let error =
        super::samples::difference(&pixels.rgba[..64 * 4 * 16], &sample.rgba[..64 * 4 * 16]);
    assert!(error < 8.0, "mean difference {error}");
}
