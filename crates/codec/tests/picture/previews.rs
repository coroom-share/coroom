use coroom_codec::picture::{Preview, prepare_rgba, preview_rgba};

use super::samples::{Sample, corners, flat};

fn preview(sample: &Sample) -> Preview {
    prepare_rgba(sample.width, sample.height, &sample.rgba)
        .expect("a picture")
        .preview
}

#[test]
fn a_preview_has_at_most_sixteen_pixels_a_side() {
    let cases = [
        ((480, 270), (16, 9)),
        ((39, 512), (1, 16)),
        ((300, 200), (16, 11)),
        ((500, 499), (16, 16)),
        ((16, 16), (16, 16)),
        ((5, 3), (5, 3)),
        ((4000, 1), (16, 1)),
    ];
    for ((width, height), expected) in cases {
        let small = preview(&flat(width, height, [10, 120, 240, 255]));
        assert_eq!((small.width, small.height), expected);
        let (pixels, rest) = small.rgb.as_chunks::<3>();
        assert_eq!(
            pixels.len(),
            usize::from(expected.0) * usize::from(expected.1)
        );
        assert!(rest.is_empty() && pixels.iter().all(|pixel| pixel == &[10, 120, 240]));
    }
}

#[test]
fn transparency_is_flattened_on_mid_grey() {
    let clear = preview(&flat(64, 64, [250, 0, 0, 0]));
    assert!(clear.rgb.iter().all(|&value| value == 128));
    let half = preview(&flat(64, 64, [255, 0, 128, 128]));
    assert_eq!(half.rgb[..3], [192, 64, 128]);
}

#[test]
fn the_placeholder_keeps_the_shape_and_the_colours() {
    let colours = [[200, 20, 20], [20, 200, 20], [20, 20, 200], [200, 200, 200]];
    let small = preview(&corners(160, 90, colours));
    let large = preview_rgba(&small, 240);
    assert_eq!((large.width, large.height), (240, 135));
    let sample = Sample {
        width: 240,
        height: 135,
        rgba: large.rgba,
    };
    for ((x, y), [r, g, b]) in [(8, 8), (231, 8), (8, 126), (231, 126)]
        .into_iter()
        .zip(colours)
    {
        let [r2, g2, b2, a] = sample.at(x, y);
        assert_eq!(a, 255);
        assert!(r.abs_diff(r2) < 12 && g.abs_diff(g2) < 12 && b.abs_diff(b2) < 12);
    }
    let steps = (1..240).map(|x| sample.at(x, 8)[0].abs_diff(sample.at(x - 1, 8)[0]));
    assert!(
        steps.max() <= Some(12),
        "the placeholder is blurred, not blocky"
    );
}

#[test]
fn a_malformed_preview_gives_a_grey_dot() {
    let malformed = [
        (0, 0, 0),
        (0, 4, 0),
        (4, 0, 12),
        (4, 4, 47),
        (4, 4, 49),
        (255, 255, 3),
    ];
    for (width, height, length) in malformed {
        let rgb = vec![7; length];
        let pixels = preview_rgba(&Preview { width, height, rgb }, 100);
        assert_eq!((pixels.width, pixels.height), (1, 1));
        assert_eq!(pixels.rgba, [128, 128, 128, 255]);
    }
}

#[test]
fn any_placeholder_side_is_accepted() {
    let small = preview(&flat(160, 90, [1, 2, 3, 255]));
    for (side, expected) in [
        (0, (1, 1)),
        (1, (1, 1)),
        (16, (16, 9)),
        (u32::MAX, (1024, 576)),
    ] {
        let pixels = preview_rgba(&small, side);
        assert_eq!((pixels.width, pixels.height), expected);
        assert_eq!(pixels.rgba[..4], [1, 2, 3, 255]);
    }
}
