use std::io::Cursor;

use coroom_server::avatar::{AvatarError, validate};
use coroom_transport::proto::api::{AVATAR_MAX_BYTES, AVATAR_SIDE_MAX};

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

fn png_of(width: u32, height: u32, color: png::ColorType, depth: png::BitDepth) -> Vec<u8> {
    let channels = match color {
        png::ColorType::Grayscale | png::ColorType::Indexed => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
    };
    let bytes_per_sample = if depth == png::BitDepth::Sixteen {
        2
    } else {
        1
    };
    let len = (width * height) as usize * channels * bytes_per_sample;
    let data: Vec<u8> = (0..len).map(|i| (i * 7 % 251) as u8).collect();
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    if color == png::ColorType::Indexed {
        encoder.set_palette(
            (0..=255u8)
                .flat_map(|i| [i, 255 - i, i / 2])
                .collect::<Vec<_>>(),
        );
    }
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(&data).expect("pixels");
    writer.finish().expect("end");
    out
}

#[test]
fn every_color_type_is_reencoded_as_eight_bit_png() {
    for (color, depth) in [
        (png::ColorType::Grayscale, png::BitDepth::Eight),
        (png::ColorType::GrayscaleAlpha, png::BitDepth::Eight),
        (png::ColorType::Rgb, png::BitDepth::Eight),
        (png::ColorType::Rgba, png::BitDepth::Eight),
        (png::ColorType::Rgba, png::BitDepth::Sixteen),
        (png::ColorType::Indexed, png::BitDepth::Eight),
    ] {
        let avatar = validate(&png_of(64, 64, color, depth)).expect("valid");
        assert_eq!(avatar.side, 64);
        let again = validate(&avatar.png).expect("the server's own PNG is valid too");
        assert_eq!(again.png, avatar.png, "{color:?}: re-encoding is stable");
        assert_eq!(again.version, avatar.version);
        let decoder = png::Decoder::new(Cursor::new(avatar.png.as_slice()));
        let reader = decoder.read_info().expect("readable");
        assert_eq!(reader.info().bit_depth, png::BitDepth::Eight);
        assert!(reader.info().uncompressed_latin1_text.is_empty());
    }
}

#[test]
fn opaque_avatars_drop_the_alpha_channel() {
    let avatar =
        validate(&png_of(32, 32, png::ColorType::Rgb, png::BitDepth::Eight)).expect("valid");
    let decoder = png::Decoder::new(Cursor::new(avatar.png.as_slice()));
    assert_eq!(
        decoder.read_info().expect("readable").info().color_type,
        png::ColorType::Rgb
    );
}

#[test]
fn wrong_shapes_and_sizes_are_rejected() {
    for (width, height) in [(64, 32), (8, 8), (AVATAR_SIDE_MAX + 1, AVATAR_SIDE_MAX + 1)] {
        assert_eq!(
            validate(&png_of(
                width,
                height,
                png::ColorType::Rgb,
                png::BitDepth::Eight
            )),
            Err(AvatarError::Dimensions { width, height })
        );
    }
    assert!(
        validate(&png_of(
            AVATAR_SIDE_MAX,
            AVATAR_SIDE_MAX,
            png::ColorType::Rgba,
            png::BitDepth::Eight
        ))
        .is_ok()
    );
}

#[test]
fn garbage_is_rejected_without_panicking() {
    assert_eq!(validate(b"GIF89a"), Err(AvatarError::NotPng));
    assert_eq!(
        validate(&[0; AVATAR_MAX_BYTES + 1]),
        Err(AvatarError::TooLarge)
    );
    let good = png_of(64, 64, png::ColorType::Rgb, png::BitDepth::Eight);
    for cut in (8..good.len()).step_by(7) {
        assert!(validate(&good[..cut]).is_err(), "cut at {cut}");
    }
    for at in (8..good.len()).step_by(5) {
        let mut bad = good.clone();
        bad[at] ^= 0x5a;
        let _ = validate(&bad);
    }
}

#[test]
fn a_header_claiming_a_huge_image_is_rejected_before_decoding() {
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(b"IHDR");
    ihdr.extend_from_slice(&60_000u32.to_be_bytes());
    ihdr.extend_from_slice(&60_000u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    let crc = crc32(&ihdr);
    let mut bomb = PNG_SIGNATURE.to_vec();
    bomb.extend_from_slice(&13u32.to_be_bytes());
    bomb.extend_from_slice(&ihdr);
    bomb.extend_from_slice(&crc.to_be_bytes());
    assert_eq!(
        validate(&bomb),
        Err(AvatarError::Dimensions {
            width: 60_000,
            height: 60_000
        })
    );
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
