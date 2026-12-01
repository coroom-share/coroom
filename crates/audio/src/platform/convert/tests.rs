use super::*;

#[test]
fn pcm16_is_a_plain_copy() {
    let format = DeviceFormat::pcm16(2);
    assert_eq!(format.bytes_per_frame(), 4);
    let pcm = [1i16, -2, 3, -4];
    let mut bytes = [0u8; 8];
    assert_eq!(format.encode(&pcm, 2, &mut bytes), 8);
    assert_eq!(bytes, [1, 0, 0xFE, 0xFF, 3, 0, 0xFC, 0xFF]);
    let mut back = Vec::new();
    assert_eq!(format.decode(&bytes, 2, &mut back), 2);
    assert_eq!(back, pcm);
}

#[test]
fn float_and_wide_integers_round_trip() {
    for sample in [
        Sample::Float32,
        Sample::Int32 { valid_bits: 24 },
        Sample::Int32 { valid_bits: 32 },
    ] {
        let format = DeviceFormat {
            sample,
            channels: 2,
        };
        assert_eq!(format.bytes_per_frame(), 8);
        let pcm = [0i16, 32_767, -32_768, 1_234];
        let mut bytes = [0u8; 16];
        assert_eq!(format.encode(&pcm, 2, &mut bytes), 16);
        let mut back = Vec::new();
        assert_eq!(format.decode(&bytes, 2, &mut back), 2);
        assert_eq!(back, pcm, "{sample:?}");
    }
    let loud = 2.0f32.to_le_bytes();
    let mut back = Vec::new();
    DeviceFormat {
        sample: Sample::Float32,
        channels: 1,
    }
    .decode(&loud, 1, &mut back);
    assert_eq!(back, [32_767]);
}

#[test]
fn channels_are_spread_and_folded() {
    let six = DeviceFormat {
        sample: Sample::Float32,
        channels: 6,
    };
    let mut bytes = [0u8; 24];
    assert_eq!(six.encode(&[8_000], 1, &mut bytes), 24);
    let mut back = Vec::new();
    assert_eq!(six.decode(&bytes, 2, &mut back), 1);
    assert_eq!(back, [8_000, 8_000]);
    let floats: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    assert!(floats[2..].iter().all(|v| *v == 0.0), "{floats:?}");
    assert_eq!(six.encode(&[100, -100], 2, &mut bytes), 24);
    assert_eq!(six.decode(&bytes, 2, &mut back), 1);
    assert_eq!(back, [100, -100]);
    assert_eq!(six.decode(&bytes, 1, &mut back), 1);
    assert_eq!(back, [0]);
    let mono = DeviceFormat::pcm16(1);
    let mut two = [0u8; 2];
    assert_eq!(mono.encode(&[1_000, 3_000], 2, &mut two), 2);
    assert_eq!(mono.decode(&two, 2, &mut back), 1);
    assert_eq!(back, [2_000, 2_000]);
}

#[test]
fn partial_frames_are_ignored() {
    let format = DeviceFormat::pcm16(2);
    let mut back = Vec::new();
    assert_eq!(format.decode(&[1, 0, 2, 0, 3], 2, &mut back), 1);
    assert_eq!(back, [1, 2]);
    let mut small = [0u8; 4];
    assert_eq!(
        format.encode(&[1, 2, 3, 4], 2, &mut small),
        4,
        "only one frame fits"
    );
    assert_eq!(small, [1, 0, 2, 0]);
    let mut odd = [0u8; 7];
    assert_eq!(format.encode(&[1, 2, 3, 4], 2, &mut odd), 4, "whole frame");
}
