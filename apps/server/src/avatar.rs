use std::io::Cursor;

use sha2::{Digest, Sha256};

use coroom_transport::proto::api::{
    AVATAR_MAX_BYTES, AVATAR_SIDE_MAX, AVATAR_SIDE_MIN, avatar_version,
};

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

const DECODE_LIMIT: usize = (AVATAR_SIDE_MAX as usize) * (AVATAR_SIDE_MAX as usize) * 8 + 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvatarError {
    TooLarge,
    NotPng,
    Dimensions { width: u32, height: u32 },
    Invalid(String),
}

impl std::fmt::Display for AvatarError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AvatarError::TooLarge => {
                write!(
                    f,
                    "the avatar is larger than {} KiB",
                    AVATAR_MAX_BYTES / 1024
                )
            }
            AvatarError::NotPng => f.write_str("the avatar must be a PNG image"),
            AvatarError::Dimensions { width, height } => write!(
                f,
                "the avatar must be square, between {AVATAR_SIDE_MIN} and {AVATAR_SIDE_MAX} \
                 pixels per side (got {width}×{height})"
            ),
            AvatarError::Invalid(why) => write!(f, "the avatar PNG is not valid: {why}"),
        }
    }
}

impl std::error::Error for AvatarError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Avatar {
    pub png: Vec<u8>,
    pub version: u64,
    pub side: u32,
}

fn invalid(why: &str) -> AvatarError {
    AvatarError::Invalid(why.to_owned())
}

pub fn validate(bytes: &[u8]) -> Result<Avatar, AvatarError> {
    if bytes.len() > AVATAR_MAX_BYTES {
        return Err(AvatarError::TooLarge);
    }
    if !bytes.starts_with(PNG_SIGNATURE) {
        return Err(AvatarError::NotPng);
    }
    let (width, height) = header_size(bytes).ok_or_else(|| invalid("missing IHDR header"))?;
    if width != height || !(AVATAR_SIDE_MIN..=AVATAR_SIDE_MAX).contains(&width) {
        return Err(AvatarError::Dimensions { width, height });
    }
    let decoding = |err: png::DecodingError| AvatarError::Invalid(err.to_string());
    let mut decoder = png::Decoder::new_with_limits(
        Cursor::new(bytes),
        png::Limits {
            bytes: DECODE_LIMIT,
        },
    );
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = decoder.read_info().map_err(decoding)?;
    if reader.info().size() != (width, height) {
        return Err(invalid("inconsistent header"));
    }
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| invalid("impossible size"))?;
    let mut pixels = vec![0; size];
    let frame = reader.next_frame(&mut pixels).map_err(decoding)?;
    reader.finish().map_err(decoding)?;
    pixels.truncate(frame.buffer_size());
    let rgba = to_rgba(&pixels, frame.color_type, width, height)?;
    let png = encode(&rgba, width)?;
    let version = avatar_version(&Sha256::digest(&png).into());
    Ok(Avatar {
        png,
        version,
        side: width,
    })
}

fn header_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let chunk = bytes.get(PNG_SIGNATURE.len()..PNG_SIGNATURE.len() + 16)?;
    if chunk[..4] != 13u32.to_be_bytes() || &chunk[4..8] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(chunk[8..12].try_into().ok()?);
    let height = u32::from_be_bytes(chunk[12..16].try_into().ok()?);
    Some((width, height))
}

type Expand = fn(&[u8]) -> [u8; 4];

fn to_rgba(
    pixels: &[u8],
    color: png::ColorType,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, AvatarError> {
    let count = (width as usize) * (height as usize);
    let (channels, expand): (usize, Expand) = match color {
        png::ColorType::Grayscale => (1, |p| [p[0], p[0], p[0], 255]),
        png::ColorType::GrayscaleAlpha => (2, |p| [p[0], p[0], p[0], p[1]]),
        png::ColorType::Rgb => (3, |p| [p[0], p[1], p[2], 255]),
        png::ColorType::Rgba => (4, |p| [p[0], p[1], p[2], p[3]]),
        png::ColorType::Indexed => return Err(invalid("palette not expanded")),
    };
    if pixels.len() < count * channels {
        return Err(invalid("missing pixels"));
    }
    Ok(pixels
        .chunks_exact(channels)
        .take(count)
        .flat_map(expand)
        .collect())
}

fn encode(rgba: &[u8], side: u32) -> Result<Vec<u8>, AvatarError> {
    let (pixels, _) = rgba.as_chunks::<4>();
    let (color, data) = if pixels.iter().all(|pixel| pixel[3] == 255) {
        let rgb = pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        (png::ColorType::Rgb, rgb)
    } else {
        (png::ColorType::Rgba, rgba.to_vec())
    };
    let failed = |err: png::EncodingError| AvatarError::Invalid(err.to_string());
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, side, side);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().map_err(failed)?;
    writer.write_image_data(&data).map_err(failed)?;
    writer.finish().map_err(failed)?;
    Ok(out)
}
