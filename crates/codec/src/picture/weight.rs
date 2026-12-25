use image::{ColorType, ImageFormat};

const WEBP: u64 = 9;

const PROGRESSIVE_JPEG: u64 = 8;

const JPEG_IN_PARTS: u64 = 16;

pub(super) fn bytes_a_pixel(source: &[u8], format: ImageFormat, colour: ColorType) -> u64 {
    let own = u64::from(colour.bytes_per_pixel());
    let converted = match colour {
        ColorType::Rgb8 | ColorType::Rgba8 => 0,
        _ if colour.has_alpha() => 4,
        _ => 3,
    };
    let working = match format {
        ImageFormat::WebP => WEBP,
        ImageFormat::Jpeg => jpeg(source),
        _ => 0,
    };
    own + converted + working
}

fn jpeg(source: &[u8]) -> u64 {
    let (mut rest, mut components) = (source.get(2..).unwrap_or_default(), None);
    while let [0xff, marker, high, low, body @ ..] = rest {
        match marker {
            0xc2 | 0xc6 | 0xca | 0xce => return PROGRESSIVE_JPEG,
            0xc0 | 0xc1 => components = body.get(5),
            0xda if components.is_some() && components == body.first() => return 0,
            0xda => break,
            0xff => {
                rest = &rest[1..];
                continue;
            }
            _ => {}
        }
        let length = usize::from(u16::from_be_bytes([*high, *low]));
        rest = rest.get(2 + length..).unwrap_or_default();
    }
    JPEG_IN_PARTS
}

pub(super) fn claims_too_much(source: &[u8]) -> bool {
    let mut rest = source.get(12..).unwrap_or_default();
    while let Some(([kind @ .., s0, s1, s2, s3], tail)) = rest.split_first_chunk::<8>() {
        let size = u32::from_le_bytes([*s0, *s1, *s2, *s3]) as usize;
        let Some(next) = tail.get(size..) else {
            return matches!(kind, b"EXIF" | b"ICCP");
        };
        rest = next.get(size % 2..).unwrap_or_default();
    }
    false
}
