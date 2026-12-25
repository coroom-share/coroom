use coroom_codec::picture::{Format, decode, prepare};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use moxcms::ColorProfile;

use super::files::webp_with;
use super::samples::{Sample, flat, interface, logo};

const DISPLAY_P3_TO_SRGB: [[f32; 3]; 3] = [
    [1.224_94, -0.224_94, 0.0],
    [-0.042_057, 1.042_057, 0.0],
    [-0.019_638, -0.078_636, 1.098_274],
];

fn with_profile(
    mut encoder: impl ImageEncoder,
    profile: &ColorProfile,
    (width, height): (u32, u32),
    pixels: &[u8],
    kind: ExtendedColorType,
) {
    let profile = profile.encode().expect("a profile");
    encoder.set_icc_profile(profile).expect("a profile");
    encoder
        .write_image(pixels, width, height, kind)
        .expect("a file");
}

fn tagged(sample: &Sample, profile: &ColorProfile) -> [Vec<u8>; 3] {
    let size = (sample.width, sample.height);
    let (mut capture, mut photo) = (Vec::new(), Vec::new());
    let encoder = PngEncoder::new(&mut capture);
    with_profile(
        encoder,
        profile,
        size,
        &sample.rgba,
        ExtendedColorType::Rgba8,
    );
    let encoder = JpegEncoder::new_with_quality(&mut photo, 100);
    with_profile(
        encoder,
        profile,
        size,
        &sample.rgb(),
        ExtendedColorType::Rgb8,
    );
    let profile = profile.encode().expect("a profile");
    [capture, photo, webp_with(sample, profile, 1)]
}

fn tagged_grey(level: u8, profile: &ColorProfile) -> [Vec<u8>; 3] {
    let mut files = [Vec::new(), Vec::new(), Vec::new()];
    let [scan, layer, photo] = &mut files;
    let (plain, seen) = ([level; 64], [level, 255].repeat(64));
    let encoder = PngEncoder::new(scan);
    with_profile(encoder, profile, (8, 8), &plain, ExtendedColorType::L8);
    let encoder = PngEncoder::new(layer);
    with_profile(encoder, profile, (8, 8), &seen, ExtendedColorType::La8);
    let encoder = JpegEncoder::new_with_quality(photo, 100);
    with_profile(encoder, profile, (8, 8), &plain, ExtendedColorType::L8);
    files
}

fn shown(source: &[u8]) -> Vec<u8> {
    let picture = prepare(source).expect("prepared");
    decode(&picture.bytes, None).expect("decoded").rgba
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
        let sample = flat(8, 8, [r, g, b, 255]);
        for source in tagged(&sample, &ColorProfile::new_display_p3()) {
            let shown = shown(&source);
            for (value, expected) in shown.iter().zip(as_srgb([r, g, b])) {
                let error = (f32::from(*value) - expected).abs();
                assert!(error <= 3.0, "{:?} for {:?}", &shown[..3], [r, g, b]);
            }
        }
    }
}

#[test]
fn a_grey_profile_sets_the_tones() {
    let levels = [(16, 20), (64, 81), (128, 146), (192, 203), (240, 243)];
    let scan = levels.map(|(level, expected)| (1.8, level, expected));
    for (gamma, level, expected) in scan.into_iter().chain([(2.3, 64, 58)]) {
        for source in tagged_grey(level, &ColorProfile::new_gray_with_gamma(gamma)) {
            let shown = shown(&source);
            assert!(shown[0].abs_diff(expected) <= 1, "{} for {level}", shown[0]);
            assert!(shown[0] == shown[1] && shown[1] == shown[2]);
        }
    }
}

#[test]
fn a_grey_profile_on_a_picture_in_colour_is_ignored() {
    let sample = interface(120, 80);
    let [capture, _, still] = tagged(&sample, &ColorProfile::new_gray_with_gamma(1.8));
    for source in [capture, still] {
        assert!(shown(&source) == sample.rgba);
    }
}

#[test]
fn an_srgb_profile_changes_nothing() {
    let sample = interface(120, 80);
    let [capture, _, still] = tagged(&sample, &ColorProfile::new_srgb());
    for source in [capture, still] {
        assert_eq!(prepare(&source).unwrap().format, Format::Png);
        assert!(shown(&source) == sample.rgba);
    }
}

#[test]
fn converting_colours_keeps_the_transparency() {
    let sample = logo(60);
    let [capture, _, still] = tagged(&sample, &ColorProfile::new_display_p3());
    for source in [capture, still] {
        let shown = shown(&source);
        let (shown, _) = shown.as_chunks::<4>();
        let (source, _) = sample.rgba.as_chunks::<4>();
        let seen = |alpha: u8| if alpha > 3 { alpha } else { 0 };
        assert!(shown.iter().zip(source).all(|(a, b)| a[3] == seen(b[3])));
        assert!(shown.iter().zip(source).any(|(a, b)| a[3] == 255 && a != b));
    }
}
