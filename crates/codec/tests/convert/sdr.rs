use coroom_codec::convert::{
    bgra_to_i420, bgra_to_i444, bgra_to_nv12_planes, bgra_to_nv24_planes, i420_to_nv12_planes,
};
use coroom_codec::{PixelFormat, RawFrame};

use crate::flat_bgra;

fn reference([r, g, b]: [u8; 3]) -> [f32; 3] {
    let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
    let (kr, kb) = (0.2126, 0.0722);
    let luma = kr * r + (1.0 - kr - kb) * g + kb * b;
    let y = 16.0 + 219.0 * luma / 255.0;
    let u = 128.0 + 224.0 * (b - luma) / (2.0 * (1.0 - kb)) / 255.0;
    let v = 128.0 + 224.0 * (r - luma) / (2.0 * (1.0 - kr)) / 255.0;
    [y, u, v]
}

#[test]
fn flat_colours_convert_to_bt709_limited_range() {
    let cases = [
        ([255, 255, 255], [235, 128, 128]),
        ([0, 0, 0], [16, 128, 128]),
        ([255, 0, 0], [63, 102, 240]),
        ([0, 255, 0], [173, 42, 26]),
        ([0, 0, 255], [32, 240, 118]),
        ([200, 100, 50], [0, 0, 0]),
    ];
    for (rgb, expected) in cases {
        let frame = flat_bgra(37, 21, 37 * 4 + 12, rgb);
        let i420 = bgra_to_i420(&frame).unwrap();
        assert_eq!(i420.format, PixelFormat::I420);
        assert_eq!(i420.stride, 37);
        assert_eq!(i420.data.len(), RawFrame::i420_len(37, 21));
        let (y, u, v) = i420.i420_planes().unwrap();
        let [ry, ru, rv] = reference(rgb);
        for (plane, reference, name) in [(y, ry, "Y"), (u, ru, "U"), (v, rv, "V")] {
            for &value in plane {
                assert!(
                    (f32::from(value) - reference).abs() <= 1.0,
                    "{name} of {rgb:?}: {value}, expected {reference:.1}"
                );
            }
        }
        if expected != [0, 0, 0] {
            for (got, want) in [y[0], u[0], v[0]].into_iter().zip(expected) {
                assert!(got.abs_diff(want) <= 1, "{rgb:?}: {got} versus {want}");
            }
        }
    }
}

#[test]
fn nv12_matches_i420() {
    let frame = flat_bgra(38, 22, 38 * 4, [200, 100, 50]);
    let i420 = bgra_to_i420(&frame).unwrap();
    let (cw, ch) = RawFrame::chroma_size(38, 22);
    let mut y = vec![0u8; 38 * 22];
    let mut uv = vec![0u8; (2 * cw * ch) as usize];
    bgra_to_nv12_planes(&frame, [(&mut y, 38), (&mut uv, 2 * cw)]).unwrap();
    let (yi, ui, vi) = i420.i420_planes().unwrap();
    assert_eq!(y.as_slice(), yi);
    for (x, pair) in uv.as_chunks::<2>().0.iter().enumerate() {
        assert!((i16::from(pair[0]) - i16::from(ui[x])).abs() <= 1);
        assert!((i16::from(pair[1]) - i16::from(vi[x])).abs() <= 1);
    }
    let mut y2 = vec![0u8; 38 * 22];
    let mut uv2 = vec![0u8; (2 * cw * ch) as usize];
    i420_to_nv12_planes(&i420, [(&mut y2, 38), (&mut uv2, 2 * cw)]).unwrap();
    assert_eq!(y2, y);
    assert_eq!(uv2[0], ui[0]);
    assert_eq!(uv2[1], vi[0]);
}

#[test]
fn i444_and_nv24_keep_full_resolution_chroma() {
    let (w, h) = (6u32, 4u32);
    let mut frame = flat_bgra(w, h, w * 4, [255, 0, 0]);
    for y in 0..h as usize {
        for x in 3..w as usize {
            let at = y * (w as usize * 4) + x * 4;
            frame.data[at..at + 4].copy_from_slice(&[255, 0, 0, 255]);
        }
    }
    let i444 = bgra_to_i444(&frame).unwrap();
    assert_eq!(i444.data.len(), RawFrame::i444_len(w, h));
    let (y, u, v) = i444.i444_planes().unwrap();
    let near = |got: [u8; 3], want: [u8; 3]| got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 1);
    assert!(near([y[2], u[2], v[2]], [63, 102, 240]), "red");
    assert!(
        near([y[3], u[3], v[3]], [32, 240, 118]),
        "blue, without mixing"
    );
    let mut ny = vec![0u8; (w * h) as usize];
    let mut nuv = vec![0u8; (2 * w * h) as usize];
    bgra_to_nv24_planes(&frame, [(&mut ny, w), (&mut nuv, 2 * w)]).unwrap();
    assert_eq!(ny.as_slice(), y);
    assert_eq!([nuv[6], nuv[7]], [u[3], v[3]]);
}

#[test]
fn wrong_inputs_are_rejected() {
    let mut frame = flat_bgra(4, 4, 16, [1, 2, 3]);
    frame.data.truncate(10);
    assert!(bgra_to_i420(&frame).is_err());
    let mut frame = flat_bgra(4, 4, 16, [1, 2, 3]);
    frame.format = PixelFormat::I420;
    assert!(bgra_to_i420(&frame).is_err());
}
