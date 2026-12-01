use coroom_render::Presenter;
use coroom_render::color::OutputMode;
use coroom_render::offscreen::OffscreenPresenter;

use crate::frames::{
    assert_close, expected_p010, flat_frame, flat_p010, pixel, presenter, rgb_to_yuv,
};

#[test]
fn p010_hdr10_is_tone_mapped_on_sdr_targets() {
    let Some(mut presenter) = presenter(32, 32) else {
        return;
    };
    eprintln!("16-bit textures: {}", presenter.has_16bit_textures());
    for codes in [
        [573, 512, 512],
        [64, 512, 512],
        [723, 512, 512],
        [400, 450, 600],
    ] {
        presenter.present(&flat_p010(32, 32, codes)).unwrap();
        let pixels = presenter.read_pixels().unwrap();
        let expected = expected_p010(codes, OutputMode::Sdr).map(|c| (c * 255.0).round() as u8);
        assert_close(
            pixel(&pixels, 32, 16, 16),
            expected,
            &format!("P010 {codes:?}"),
        );
    }
    presenter
        .present(&flat_p010(32, 32, [573, 512, 512]))
        .unwrap();
    let white = pixel(&presenter.read_pixels().unwrap(), 32, 3, 3);
    assert!(white.iter().all(|c| *c >= 245), "{white:?}");
}

#[test]
fn p010_hdr10_extends_above_sdr_white_on_hdr_targets() {
    let mut presenter = match OffscreenPresenter::hdr(16, 16, 8.0) {
        Ok(presenter) => presenter,
        Err(err) => {
            eprintln!("WARNING: render test skipped ({err})");
            return;
        }
    };
    presenter
        .present(&flat_p010(16, 16, [723, 512, 512]))
        .unwrap();
    let pixels = presenter.read_pixels_f32().unwrap();
    let expected = expected_p010([723, 512, 512], OutputMode::Hdr { headroom: 8.0 });
    let got = pixels[8 * 16 + 8];
    assert!(got[0] > 1.5, "{got:?}");
    for c in 0..3 {
        assert!(
            (got[c] - expected[c]).abs() < 0.03,
            "{got:?} versus {expected:?}"
        );
    }
    presenter
        .present(&flat_frame(16, 16, rgb_to_yuv([200, 100, 50])))
        .unwrap();
    let sdr = presenter.read_pixels_f32().unwrap()[0];
    assert!((sdr[0] - 200.0 / 255.0).abs() < 0.015, "{sdr:?}");
}
