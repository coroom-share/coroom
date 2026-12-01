use coroom_codec::color::{
    BT709_TO_BT2020, BT2020_TO_BT709, f16_to_f32, f32_to_f16, linear_to_srgb, mul3, pq_from_nits,
    pq_to_nits, srgb_to_linear, tone_map,
};
use coroom_codec::{ColorSpace, VideoFormat};

#[test]
fn pq_round_trips_and_hits_reference_points() {
    assert!((pq_from_nits(100.0) - 0.508).abs() < 0.002);
    assert!((pq_from_nits(1000.0) - 0.752).abs() < 0.002);
    assert!((pq_from_nits(10_000.0) - 1.0).abs() < 1e-6);
    assert_eq!(pq_from_nits(0.0).max(0.0), pq_from_nits(0.0));
    assert!(pq_from_nits(0.0) < 1e-6);
    for nits in [0.1, 1.0, 80.0, 203.0, 600.0, 4000.0] {
        let back = pq_to_nits(pq_from_nits(nits));
        assert!((back - nits).abs() / nits < 1e-3, "{nits} → {back}");
    }
}

#[test]
fn primaries_matrices_are_inverse_and_keep_white() {
    let white = mul3(&BT709_TO_BT2020, [1.0, 1.0, 1.0]);
    for c in white {
        assert!((c - 1.0).abs() < 1e-4, "{white:?}");
    }
    for rgb in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.2, 0.5, 0.9]] {
        let back = mul3(&BT2020_TO_BT709, mul3(&BT709_TO_BT2020, rgb));
        for (a, b) in back.iter().zip(rgb) {
            assert!((a - b).abs() < 1e-4, "{rgb:?} → {back:?}");
        }
    }
}

#[test]
fn srgb_curve_round_trips_with_sign() {
    for v in [-0.5, 0.0, 0.002, 0.04, 0.2, 0.5, 1.0, 1.5] {
        let back = linear_to_srgb(srgb_to_linear(v));
        assert!((back - v).abs() < 1e-5, "{v} → {back}");
    }
    assert!((srgb_to_linear(0.5) - 0.214).abs() < 0.001);
}

#[test]
fn tone_mapping_keeps_sdr_and_compresses_highlights() {
    assert_eq!(tone_map([0.5, 0.2, 0.1]), [0.5, 0.2, 0.1]);
    assert_eq!(tone_map([-0.1, 0.2, 0.1]), [0.0, 0.2, 0.1]);
    let mut last = 0.0;
    for i in 0..400 {
        let x = i as f32 * 0.125;
        let [y, _, _] = tone_map([x, x, x]);
        assert!((0.0..1.0).contains(&y), "{x} → {y}");
        assert!(y >= last, "monotonic");
        last = y;
    }
    let [r, g, b] = tone_map([1.0, 1.0, 1.0]);
    assert!((r - 0.95).abs() < 1e-6 && r == g && g == b);
    let [r, g, _] = tone_map([4.0, 2.0, 0.0]);
    assert!((r / g - 2.0).abs() < 1e-5);
}

#[test]
fn half_floats_convert_both_ways() {
    for (bits, value) in [
        (0x0000, 0.0),
        (0x3c00, 1.0),
        (0xc000, -2.0),
        (0x3800, 0.5),
        (0x7bff, 65504.0),
        (0x0001, 5.960_464_5e-8),
    ] {
        assert_eq!(f16_to_f32(bits), value, "{bits:#06x}");
        assert_eq!(f32_to_f16(value), bits, "{value}");
    }
    assert!(f16_to_f32(0x7c00).is_infinite());
    for v in [0.1f32, 1.25, 12.5, 0.0003] {
        let back = f16_to_f32(f32_to_f16(v));
        assert!((back - v).abs() / v < 1e-3, "{v} → {back}");
    }
}

#[test]
fn formats_read_in_english() {
    assert_eq!(VideoFormat::SDR_420.to_string(), "4:2:0 SDR");
    assert_eq!(VideoFormat::SDR_444.to_string(), "4:4:4 SDR");
    assert_eq!(VideoFormat::HDR10_420.to_string(), "4:2:0 HDR10 10 bits");
    assert_eq!(VideoFormat::HDR10_420.bit_depth(), 10);
    assert_eq!(VideoFormat::default(), VideoFormat::SDR_420);
    assert_eq!(
        ColorSpace::HDR10.to_string(),
        "BT.2020 PQ (HDR10), limited range"
    );
}
