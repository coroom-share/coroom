use coroom_codec::picture::{Format, decode, prepare};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use moxcms::ColorProfile;

use super::samples::{Sample, flat, interface, logo};

const DISPLAY_P3_TO_SRGB: [[f32; 3]; 3] = [
    [1.224_94, -0.224_94, 0.0],
    [-0.042_057, 1.042_057, 0.0],
    [-0.019_638, -0.078_636, 1.098_274],
];

fn tagged(sample: &Sample, profile: &ColorProfile) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = PngEncoder::new(&mut out);
    let profile = profile.encode().expect("a profile");
    encoder.set_icc_profile(profile).expect("an iCCP chunk");
    let (width, height) = (sample.width, sample.height);
    encoder
        .write_image(&sample.rgba, width, height, ExtendedColorType::Rgba8)
        .expect("a PNG");
    out
}

fn as_srgb(colour: [u8; 3]) -> [f32; 3] {
    let linear = colour.map(|value| match f32::from(value) / 255.0 {
        value if value <= 0.040_45 => value / 12.92,
        value => ((value + 0.055) / 1.055).powf(2.4),
    });
    DISPLAY_P3_TO_SRGB.map(|row| {
        let value: f32 = row.iter().zip(linear).map(|(a, b)| a * b).sum();
        let curve = match value.clamp(0.0, 1.0) {
            value if value <= 0.003_130_8 => value * 12.92,
            value => 1.055 * value.powf(1.0 / 2.4) - 0.055,
        };
        curve * 255.0
    })
}

#[test]
fn a_wide_gamut_picture_keeps_its_colours_in_srgb() {
    let colours = [
        [200, 60, 40],
        [90, 180, 70],
        [30, 80, 220],
        [128, 128, 128],
        [255, 0, 0],
    ];
    for [r, g, b] in colours {
        let source = tagged(&flat(8, 8, [r, g, b, 255]), &ColorProfile::new_display_p3());
        let pixels = decode(&prepare(&source).unwrap().bytes, None).unwrap();
        for (shown, expected) in pixels.rgba.iter().zip(as_srgb([r, g, b])) {
            let error = (f32::from(*shown) - expected).abs();
            assert!(error <= 1.5, "{:?} for {:?}", &pixels.rgba[..3], [r, g, b]);
        }
    }
}

#[test]
fn an_srgb_profile_changes_nothing() {
    let sample = interface(120, 80);
    let picture = prepare(&tagged(&sample, &ColorProfile::new_srgb())).unwrap();
    assert_eq!(picture.format, Format::Png);
    assert!(decode(&picture.bytes, None).unwrap().rgba == sample.rgba);
}

#[test]
fn converting_colours_keeps_the_transparency() {
    let sample = logo(60);
    let picture = prepare(&tagged(&sample, &ColorProfile::new_display_p3())).unwrap();
    let shown = decode(&picture.bytes, None).unwrap();
    let (shown, _) = shown.rgba.as_chunks::<4>();
    let (source, _) = sample.rgba.as_chunks::<4>();
    assert!(shown.iter().zip(source).all(|(a, b)| a[3] == b[3]));
    assert!(shown.iter().zip(source).any(|(a, b)| a[..3] != b[..3]));
}
