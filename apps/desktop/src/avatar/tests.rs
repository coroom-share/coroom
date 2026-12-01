use super::*;

fn photo(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        image::Rgba([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8, 255])
    })
}

fn encoded(image: &RgbaImage, format: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut out, format)
        .expect("encode");
    out.into_inner()
}

#[test]
fn a_wide_photo_becomes_its_centred_square_reduced() {
    let wide = RgbaImage::from_fn(900, 300, |x, _| match x {
        0..300 => image::Rgba([255, 0, 0, 255]),
        300..600 => image::Rgba([0, 255, 0, 255]),
        _ => image::Rgba([0, 0, 255, 255]),
    });
    let png = prepare(&encoded(&wide, ImageFormat::Png)).expect("prepared");
    let square = decode(&png).expect("legible");
    assert_eq!(square.dimensions(), (AVATAR_SIDE_MAX, AVATAR_SIDE_MAX));
    assert_eq!(square.get_pixel(128, 128).0, [0, 255, 0, 255]);
    assert!(png.len() <= AVATAR_MAX_BYTES);
}

#[test]
fn jpeg_and_webp_are_accepted_and_small_images_are_not_enlarged() {
    let jpeg = prepare(&encoded(&photo(640, 480), ImageFormat::Jpeg)).expect("JPEG");
    assert_eq!(decode(&jpeg).expect("legible").width(), AVATAR_SIDE_MAX);
    let webp = prepare(&encoded(&photo(100, 120), ImageFormat::WebP)).expect("WebP");
    assert_eq!(decode(&webp).expect("legible").dimensions(), (100, 100));
}

fn oriented_png(image: &RgbaImage, orientation: u16) -> Vec<u8> {
    let mut exif = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
    exif.extend_from_slice(&orientation.to_be_bytes());
    exif.extend_from_slice(&[0; 6]);
    let mut out = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut out);
    encoder.set_exif_metadata(exif).expect("EXIF in PNG");
    encoder
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("encode");
    out
}

#[test]
fn the_exif_orientation_turns_the_reduced_square() {
    let red = [255, 0, 0, 255];
    let blue = [0, 0, 255, 255];
    let photo = RgbaImage::from_fn(600, 300, |x, y| match (x, y) {
        (150..450, 0..150) => image::Rgba(red),
        (150..450, _) => image::Rgba(blue),
        _ => image::Rgba([0, 255, 0, 255]),
    });
    let middle = AVATAR_SIDE_MAX / 2;
    let (near, far) = (middle / 2, middle + middle / 2);
    let cases = [
        (1, (middle, near), (middle, far)),
        (3, (middle, far), (middle, near)),
        (6, (far, middle), (near, middle)),
        (8, (near, middle), (far, middle)),
        (2, (middle, near), (middle, far)),
        (4, (middle, far), (middle, near)),
    ];
    for (orientation, at_red, at_blue) in cases {
        let png = prepare(&oriented_png(&photo, orientation)).expect("prepared");
        let square = decode(&png).expect("legible");
        assert_eq!(square.dimensions(), (AVATAR_SIDE_MAX, AVATAR_SIDE_MAX));
        assert_eq!(
            square.get_pixel(at_red.0, at_red.1).0,
            red,
            "orientation {orientation}"
        );
        assert_eq!(
            square.get_pixel(at_blue.0, at_blue.1).0,
            blue,
            "orientation {orientation}"
        );
    }
}

#[test]
fn every_pixel_format_is_cropped_and_reduced() {
    let gray = image::GrayImage::from_fn(700, 400, |x, _| image::Luma([(x % 256) as u8]));
    let rgb16 = image::ImageBuffer::<image::Rgb<u16>, _>::from_pixel(
        400,
        700,
        image::Rgb([65535, 0, 32768]),
    );
    let rgba16 = image::ImageBuffer::<image::Rgba<u16>, _>::from_pixel(
        100,
        90,
        image::Rgba([0, 65535, 0, 65535]),
    );
    for (source, side, colour) in [
        (image::DynamicImage::from(gray), AVATAR_SIDE_MAX, None),
        (
            image::DynamicImage::from(rgb16),
            AVATAR_SIDE_MAX,
            Some([255, 0, 128, 255]),
        ),
        (
            image::DynamicImage::from(rgba16),
            90,
            Some([0, 255, 0, 255]),
        ),
    ] {
        let mut bytes = Cursor::new(Vec::new());
        source.write_to(&mut bytes, ImageFormat::Png).expect("PNG");
        let square = decode(&prepare(bytes.get_ref()).expect("prepared")).expect("legible");
        assert_eq!(square.dimensions(), (side, side));
        if let Some(colour) = colour {
            assert_eq!(square.get_pixel(side / 2, side / 2).0, colour);
        }
    }
}

#[test]
fn bad_images_are_explained_not_panicked_on() {
    assert_eq!(prepare(b"not an image"), Err(PrepareError::Unsupported));
    assert_eq!(
        prepare(&encoded(&photo(64, 8), ImageFormat::Png)),
        Err(PrepareError::TooSmall)
    );
    let gif = b"GIF89a\x01\x00\x01\x00\x00\x00\x00;";
    assert_eq!(prepare(gif), Err(PrepareError::Unsupported));
    let good = encoded(&photo(64, 64), ImageFormat::Png);
    for cut in (16..good.len()).step_by(97) {
        assert!(prepare(&good[..cut]).is_err(), "cut at {cut}");
    }
    let jpeg = encoded(&photo(64, 64), ImageFormat::Jpeg);
    for at in (2..jpeg.len()).step_by(13) {
        let mut bad = jpeg.clone();
        bad[at] ^= 0xa5;
        let _ = prepare(&bad);
    }
}

#[test]
fn a_header_claiming_a_huge_image_is_rejected_by_the_limits() {
    let mut png = encoded(&photo(16, 16), ImageFormat::Png);
    png[16..20].copy_from_slice(&50_000u32.to_be_bytes());
    png[20..24].copy_from_slice(&50_000u32.to_be_bytes());
    let crc = crc32(&png[12..29]);
    png[29..33].copy_from_slice(&crc.to_be_bytes());
    assert_eq!(prepare(&png), Err(PrepareError::TooLarge));
    assert!(decode(&png).is_none());
}

#[test]
fn server_avatars_must_be_square_png_of_allowed_size() {
    assert!(decode(&encoded(&photo(64, 64), ImageFormat::Png)).is_some());
    assert!(decode(&encoded(&photo(64, 32), ImageFormat::Png)).is_none());
    assert!(decode(&encoded(&photo(300, 300), ImageFormat::Png)).is_none());
    assert!(decode(&encoded(&photo(64, 64), ImageFormat::Jpeg)).is_none());
    assert!(decode(b"\x89PNG\r\n\x1a\n").is_none());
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

mod more;
