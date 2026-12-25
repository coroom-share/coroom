use gif::Frame;

use super::Unpacked;

fn unpack(codes: &[u8], count: usize) -> Option<Unpacked> {
    super::unpack(codes.iter().copied(), count)
}

fn packed(pixels: &[u8]) -> Vec<u8> {
    let mut frame = Frame {
        buffer: pixels.to_vec().into(),
        ..Frame::default()
    };
    frame.make_lzw_pre_encoded();
    frame.buffer.into_owned()
}

fn pixels(seed: u32, count: usize, colours: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(0x9e37_79b1) | 1;
    let mut run = 0;
    let next = |_| {
        if run == 0 {
            state = state.wrapping_mul(0x2c1b_3c6d).rotate_left(11);
            run = state % 9;
        } else {
            run -= 1;
        }
        (state >> 8) as u8 % colours as u8
    };
    (0..count).map(next).collect()
}

#[test]
fn codes_give_back_the_pixels_they_came_from() {
    for colours in [2, 3, 4, 7, 16, 100, 255] {
        for count in [1, 2, 3, 130, 5000, 60_000] {
            let pixels = pixels(colours, count, colours);
            let codes = packed(&pixels);
            let drawn = unpack(&codes, count).unwrap();
            assert!(drawn.pixels == pixels, "{count} pixels, {colours} colours");
            assert!(unpack(&codes, count + 1).is_none());
        }
    }
}

#[test]
fn cut_codes_hold_the_same_pixels_and_nothing_after_them() {
    for count in 1..400 {
        let pixels = pixels(count as u32, count, 16);
        let codes = packed(&pixels);
        let hidden = [&codes[..], b"hidden after the end"].concat();
        let cut = unpack(&hidden, count).unwrap().cut(&hidden);
        assert_eq!(cut, codes);
        let fewer = unpack(&codes, count / 2 + 1).unwrap();
        let shorter = fewer.cut(&codes);
        assert!(shorter.len() <= codes.len());
        let again = unpack(&shorter, count / 2 + 1).unwrap();
        assert!(again.pixels == pixels[..count / 2 + 1] && again.cut(&shorter) == shorter);
        assert!(unpack(&shorter, count / 2 + 2).is_none(), "a hidden pixel");
    }
}

#[test]
fn a_table_that_stays_full_is_read_on() {
    let mut codes = vec![2];
    let (mut held, mut waiting) = (0u32, 0);
    let mut write = |code: u32, bits: u32| {
        held |= code << waiting;
        waiting += bits;
        while waiting >= 8 {
            codes.push(held as u8);
            held >>= 8;
            waiting -= 8;
        }
    };
    let (mut bits, mut next) = (3, 6);
    for at in 0..6000u32 {
        write(at % 4, bits);
        if at > 0 && next < 4096 {
            next += 1;
            bits = (32 - u32::leading_zeros(next)).min(12);
        }
    }
    write(5, bits);
    write(0, 7);
    let drawn = unpack(&codes, 6000).unwrap();
    assert!((0..6000).all(|at| drawn.pixels[at] == (at % 4) as u8));
}

#[test]
fn wrong_codes_are_refused() {
    let refused: [&[u8]; 7] = [
        &[],
        &[0, 1, 2],
        &[9, 1, 2],
        &[2],
        &[2, 0b0000_0101],
        &[2, 0b0011_0100],
        &[2, 0b1100_0100, 0b0000_0001],
    ];
    for codes in refused {
        assert!(unpack(codes, 4).is_none(), "{codes:?}");
    }
    assert!(unpack(&[2, 0x44, 0x01], 0).is_some());
}
