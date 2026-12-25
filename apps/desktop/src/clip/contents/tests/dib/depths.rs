use super::*;

#[test]
fn sixteen_and_twenty_four_bits_are_scaled_and_aligned() {
    let after = vec![0x00, 0x7C, 0xE0, 0x03, 0x1F, 0x00, 0xAA, 0xAA];
    let dib = Dib {
        width: 3,
        height: 1,
        bits: 16,
        after: after.clone(),
        ..Dib::default()
    };
    let colours = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
    assert_eq!(dib.pixels().unwrap(), colours);
    let mut masks = words(&[0xF800, 0x07E0, 0x001F]);
    masks.extend([0x00, 0xF8, 0xE0, 0x07, 0x10, 0x84, 0xAA, 0xAA]);
    let dib = Dib {
        compression: 3,
        after: masks,
        ..dib
    };
    let colours = [[255, 0, 0, 255], [0, 255, 0, 255], [132, 130, 132, 255]];
    assert_eq!(dib.pixels().unwrap(), colours);
    let dib = Dib {
        bits: 24,
        after: vec![3, 2, 1, 6, 5, 4, 0, 0, 9, 8, 7, 12, 11, 10, 0, 0],
        ..Dib::default()
    };
    let top = [[7, 8, 9, 255], [10, 11, 12, 255]];
    let bottom = [[1, 2, 3, 255], [4, 5, 6, 255]];
    assert_eq!(dib.pixels().unwrap(), [top, bottom].concat());
}

#[test]
fn palettes_are_read_with_their_real_length() {
    let palette = [0x0003_0201, 0x0006_0504, 0x0009_0807];
    let shades = [[3, 2, 1, 255], [6, 5, 4, 255], [9, 8, 7, 255]];
    let mixed = [shades[2], shades[0], shades[1]];
    let dib = |bits, used, table: &[u32], pixels: &[u8]| {
        let dib = Dib {
            width: 3,
            height: 1,
            bits,
            used,
            after: [&words(table), pixels].concat(),
            ..Dib::default()
        };
        dib.pixels().unwrap()
    };
    assert_eq!(dib(8, 3, &palette, &[2, 0, 1, 9]), mixed);
    assert_eq!(dib(4, 3, &palette, &[0x20, 0x1F, 0, 0]), mixed);
    let black = [shades[2], [0, 0, 0, 255], shades[1]];
    assert_eq!(
        dib(8, 3, &palette, &[2, 200, 1, 9]),
        black,
        "no such colour"
    );
    let mut whole = palette.to_vec();
    whole.resize(256, 0xAA);
    assert_eq!(dib(8, 0, &whole, &[2, 0, 1, 9]), mixed, "256 when not said");
    let two = [shades[0], shades[1], shades[0]];
    assert_eq!(dib(1, 0, &palette[..2], &[0b0101_0000, 0, 0, 0]), two);
    let pixels = words(&palette);
    assert_eq!(
        dib(32, 300, &[0xAA; 300], &pixels),
        shades,
        "only suggested"
    );
}
