use coroom_render::color::{
    ColorInfo, ColorMatrix, OutputMode, apply, f16_to_f32, linear_to_srgb, output, pq_to_nits,
    srgb_to_linear, tone_map, tone_map_peak, yuv_to_rgb,
};

fn close(a: [f32; 3], b: [f32; 3], tolerance: f32) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tolerance)
}

#[test]
fn bt709_limited_bars_invert() {
    let m = yuv_to_rgb(ColorInfo::SDR, 8, 255.0);
    let s = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
    assert!(close(apply(&m, s([235, 128, 128])), [1.0, 1.0, 1.0], 1e-3));
    assert!(close(apply(&m, s([16, 128, 128])), [0.0, 0.0, 0.0], 1e-3));
    assert!(close(apply(&m, s([63, 102, 240])), [1.0, 0.0, 0.0], 0.01));
    assert!(close(apply(&m, s([173, 42, 26])), [0.0, 1.0, 0.0], 0.01));
    assert!(close(apply(&m, s([32, 240, 118])), [0.0, 0.0, 1.0], 0.01));
}

#[test]
fn bt2020_ten_bit_matrix_inverts() {
    let scale = 65535.0 / 64.0;
    let m = yuv_to_rgb(ColorInfo::HDR10, 10, scale);
    let s = |c: [u16; 3]| c.map(|v| f32::from(v) * 64.0 / 65535.0);
    assert!(close(apply(&m, s([940, 512, 512])), [1.0, 1.0, 1.0], 2e-3));
    assert!(close(apply(&m, s([64, 512, 512])), [0.0, 0.0, 0.0], 2e-3));
    let (kr, kb) = ColorMatrix::Bt2020.coefficients();
    let y = 64.0 + 876.0 * kr;
    let cb = 512.0 + 896.0 * (-kr) / (2.0 * (1.0 - kb));
    let cr = 512.0 + 896.0 * (1.0 - kr) / (2.0 * (1.0 - kr));
    let red = apply(&m, [y, cb, cr].map(|v| v.round() * 64.0 / 65535.0));
    assert!(close(red, [1.0, 0.0, 0.0], 5e-3), "{red:?}");
}

#[test]
fn full_range_has_no_offsets() {
    let full = ColorInfo {
        full_range: true,
        ..ColorInfo::SDR
    };
    let m = yuv_to_rgb(full, 8, 255.0);
    assert!(close(
        apply(&m, [1.0, 128.0 / 255.0, 128.0 / 255.0]),
        [1.0; 3],
        1e-3
    ));
    assert!(close(
        apply(&m, [0.0, 128.0 / 255.0, 128.0 / 255.0]),
        [0.0; 3],
        1e-3
    ));
}

#[test]
fn pq_output_tone_maps_or_extends() {
    let white = 0.580_689;
    let sdr = output([white; 3], ColorInfo::HDR10, OutputMode::Sdr);
    assert!(sdr.iter().all(|c| (0.97..=1.0).contains(c)), "{sdr:?}");
    let hdr = output(
        [white; 3],
        ColorInfo::HDR10,
        OutputMode::Hdr { headroom: 4.0 },
    );
    assert!(close(hdr, [1.0; 3], 2e-3), "{hdr:?}");
    let bright = 0.751_827;
    let sdr = output([bright; 3], ColorInfo::HDR10, OutputMode::Sdr);
    assert!(sdr.iter().all(|c| *c <= 1.0 && *c > 0.98));
    let hdr = output(
        [bright; 3],
        ColorInfo::HDR10,
        OutputMode::Hdr { headroom: 8.0 },
    );
    assert!(
        (hdr[0] - linear_to_srgb(1000.0 / 203.0)).abs() < 0.01,
        "{hdr:?}"
    );
    let flat = output(
        [bright; 3],
        ColorInfo::HDR10,
        OutputMode::Hdr { headroom: 1.0 },
    );
    assert!(flat.iter().all(|c| *c <= 1.0));
    let sdr_in = [0.25, 0.5, 1.2];
    assert_eq!(
        output(sdr_in, ColorInfo::SDR, OutputMode::Hdr { headroom: 4.0 }),
        [0.25, 0.5, 1.0]
    );
}

#[test]
fn half_floats_read_back() {
    assert_eq!(f16_to_f32(0x3c00), 1.0);
    assert_eq!(f16_to_f32(0xc000), -2.0);
    assert_eq!(f16_to_f32(0x0001), 5.960_464_5e-8);
}

#[test]
fn transfer_curves_match_the_references() {
    assert!((pq_to_nits(0.580_689) - 203.0).abs() < 0.5);
    assert!((pq_to_nits(1.0) - 10_000.0).abs() < 1.0);
    assert!(pq_to_nits(0.0) < 1e-3);
    for v in [-0.3, 0.001, 0.2, 0.7, 1.0, 2.5] {
        assert!((srgb_to_linear(linear_to_srgb(v)) - v).abs() < 1e-5);
    }
    let mut last = 0.0;
    for i in 0..200 {
        let [y, _, _] = tone_map([i as f32 * 0.25; 3]);
        assert!(y >= last && y < 1.0);
        last = y;
    }
    assert_eq!(tone_map_peak([2.0, 1.0, 0.0], 4.0), [2.0, 1.0, 0.0]);
}
