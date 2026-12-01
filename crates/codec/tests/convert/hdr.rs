use coroom_codec::convert::{
    TenBitPlanes, planar10_to_p010, rgba16f_to_bgra, to_hdr10_planes, to_p010,
};
use coroom_codec::{ColorSpace, PixelFormat, RawFrame};

use crate::{flat_bgra, flat_rgba16f};

fn p010_word(plane: &[u8], index: usize) -> u16 {
    u16::from_le_bytes([plane[2 * index], plane[2 * index + 1]]) >> 6
}

#[test]
fn hdr10_conversion_hits_known_codes() {
    let white = to_p010(&flat_bgra(4, 2, 16, [255, 255, 255])).unwrap();
    assert_eq!(white.format, PixelFormat::P010);
    assert_eq!(white.color, ColorSpace::HDR10);
    let (y, uv) = white.p010_planes().unwrap();
    assert!(
        (i32::from(p010_word(y, 0)) - 573).abs() <= 1,
        "{}",
        p010_word(y, 0)
    );
    assert_eq!((p010_word(uv, 0), p010_word(uv, 1)), (512, 512));
    let black = to_p010(&flat_bgra(4, 2, 16, [0, 0, 0])).unwrap();
    assert_eq!(p010_word(black.p010_planes().unwrap().0, 0), 64);
    let bright = to_p010(&flat_rgba16f(4, 2, [12.5, 12.5, 12.5])).unwrap();
    let code = p010_word(bright.p010_planes().unwrap().0, 3);
    assert!((i32::from(code) - 723).abs() <= 1, "{code}");
    let red = to_p010(&flat_bgra(2, 2, 8, [255, 0, 0])).unwrap();
    let (_, uv) = red.p010_planes().unwrap();
    assert!(p010_word(uv, 0) < 512 && p010_word(uv, 1) > 600);
}

#[test]
fn hdr10_planar_matches_p010_and_converts_back() {
    let frame = flat_bgra(6, 4, 24, [200, 100, 50]);
    let p010 = to_p010(&frame).unwrap();
    let (cw, ch) = RawFrame::chroma_size(6, 4);
    let (mut y, mut u, mut v) = (
        vec![0u8; 2 * 6 * 4],
        vec![0u8; (2 * cw * ch) as usize],
        vec![0u8; (2 * cw * ch) as usize],
    );
    to_hdr10_planes(
        &frame,
        TenBitPlanes::Planar {
            y: (&mut y, 12),
            u: (&mut u, 2 * cw),
            v: (&mut v, 2 * cw),
        },
    )
    .unwrap();
    let back = planar10_to_p010(
        (6, 4),
        [(&y, 12), (&u, 2 * cw as usize), (&v, 2 * cw as usize)],
    )
    .unwrap();
    assert_eq!(back, p010.data);
}

#[test]
fn hdr_capture_tone_maps_to_sdr() {
    let white = rgba16f_to_bgra(&flat_rgba16f(2, 2, [2.5375, 2.5375, 2.5375])).unwrap();
    assert!(white.data[0] >= 245, "{}", white.data[0]);
    let bright = rgba16f_to_bgra(&flat_rgba16f(2, 2, [12.5, 12.5, 12.5])).unwrap();
    assert!(bright.data[0] >= white.data[0]);
    let grey = 0.214 * 2.5375;
    let mid = rgba16f_to_bgra(&flat_rgba16f(2, 2, [grey, grey, grey])).unwrap();
    assert!((i32::from(mid.data[1]) - 128).abs() <= 2, "{}", mid.data[1]);
    assert_eq!(mid.format, PixelFormat::Bgra);
}
