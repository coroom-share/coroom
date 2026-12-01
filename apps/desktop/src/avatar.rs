use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::{ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits, RgbaImage};

use coroom_transport::crypto::sha256;
use coroom_transport::proto::api::{
    AVATAR_MAX_BYTES, AVATAR_SIDE_MAX, AVATAR_SIDE_MIN, avatar_version,
};

mod cache;
pub use cache::*;

pub const SOURCE_MAX_BYTES: u64 = 40 * 1024 * 1024;

pub const SOURCE_MAX_SIDE: u32 = 12_000;

const SOURCE_MAX_ALLOC: u64 = 768 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrepareError {
    Unreadable,
    TooLarge,
    Unsupported,
    Damaged,
    TooSmall,
}

impl PrepareError {
    pub fn message(&self) -> &'static str {
        match self {
            PrepareError::Unreadable => t!("avatar-not-can-read"),
            PrepareError::TooLarge => t!("avatar-too-large"),
            PrepareError::Unsupported => t!("avatar-format-not-admitted"),
            PrepareError::Damaged => t!("avatar-damaged"),
            PrepareError::TooSmall => t!("avatar-too-small"),
        }
    }
}

pub fn prepare_file(path: &Path) -> Result<Vec<u8>, PrepareError> {
    let size = std::fs::metadata(path)
        .map_err(|_| PrepareError::Unreadable)?
        .len();
    if size > SOURCE_MAX_BYTES {
        return Err(PrepareError::TooLarge);
    }
    let bytes = std::fs::read(path).map_err(|_| PrepareError::Unreadable)?;
    prepare(&bytes)
}

pub fn prepare(bytes: &[u8]) -> Result<Vec<u8>, PrepareError> {
    if bytes.len() as u64 > SOURCE_MAX_BYTES {
        return Err(PrepareError::TooLarge);
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| PrepareError::Unreadable)?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err(PrepareError::Unsupported);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(SOURCE_MAX_SIDE);
    limits.max_image_height = Some(SOURCE_MAX_SIDE);
    limits.max_alloc = Some(SOURCE_MAX_ALLOC);
    let mut reader = reader;
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(decode_error)?;
    let orientation = decoder.orientation().ok();
    let image = image::DynamicImage::from_decoder(decoder).map_err(decode_error)?;
    let side = image.width().min(image.height());
    if side < AVATAR_SIDE_MIN {
        return Err(PrepareError::TooSmall);
    }
    let mut square = centred_square(&image, side.min(AVATAR_SIDE_MAX));
    drop(image);
    if let Some(orientation) = orientation {
        square.apply_orientation(orientation);
    }
    let png = encode_png(&square.into_rgba8());
    debug_assert!(png.len() <= AVATAR_MAX_BYTES, "{} B", png.len());
    Ok(png)
}

fn centred_square(image: &image::DynamicImage, target: u32) -> image::DynamicImage {
    use image::DynamicImage as D;
    use image::imageops::{crop_imm, thumbnail};
    let side = image.width().min(image.height());
    let x = (image.width() - side) / 2;
    let y = (image.height() - side) / 2;
    macro_rules! square {
        ($buffer:expr) => {{
            let view = crop_imm($buffer, x, y, side, side);
            if target < side {
                D::from(thumbnail(&*view, target, target))
            } else {
                D::from(view.to_image())
            }
        }};
    }
    match image {
        D::ImageLuma8(buffer) => square!(buffer),
        D::ImageLumaA8(buffer) => square!(buffer),
        D::ImageRgb8(buffer) => square!(buffer),
        D::ImageRgba8(buffer) => square!(buffer),
        D::ImageLuma16(buffer) => square!(buffer),
        D::ImageLumaA16(buffer) => square!(buffer),
        D::ImageRgb16(buffer) => square!(buffer),
        D::ImageRgba16(buffer) => square!(buffer),
        D::ImageRgb32F(buffer) => square!(buffer),
        D::ImageRgba32F(buffer) => square!(buffer),
        other => square!(other),
    }
}

fn decode_error(err: image::ImageError) -> PrepareError {
    match err {
        image::ImageError::Limits(_) => PrepareError::TooLarge,
        image::ImageError::Unsupported(_) => PrepareError::Unsupported,
        _ => PrepareError::Damaged,
    }
}

fn encode_png(image: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new_with_quality(
        &mut out,
        image::codecs::png::CompressionType::Best,
        image::codecs::png::FilterType::Adaptive,
    );
    let written = encoder.write_image(
        image.as_raw(),
        image.width(),
        image.height(),
        image::ExtendedColorType::Rgba8,
    );
    debug_assert!(written.is_ok(), "{written:?}");
    out
}

pub fn matches_version(png: &[u8], version: u64) -> bool {
    avatar_version(&sha256(png)) == version
}

pub fn decode(png: &[u8]) -> Option<RgbaImage> {
    if png.len() > AVATAR_MAX_BYTES {
        return None;
    }
    let mut reader = ImageReader::with_format(Cursor::new(png), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(AVATAR_SIDE_MAX);
    limits.max_image_height = Some(AVATAR_SIDE_MAX);
    limits.max_alloc = Some(u64::from(AVATAR_SIDE_MAX * AVATAR_SIDE_MAX) * 16);
    reader.limits(limits);
    let image = reader.decode().ok()?.into_rgba8();
    let side = image.width();
    (side == image.height() && (AVATAR_SIDE_MIN..=AVATAR_SIDE_MAX).contains(&side)).then_some(image)
}

pub fn levels(image: &RgbaImage) -> Vec<RgbaImage> {
    let mut out = vec![image.clone()];
    while let Some(last) = out.last()
        && last.width() / 2 >= 32
    {
        let half = last.width() / 2;
        let smaller = image::imageops::thumbnail(last, half, half);
        out.push(smaller);
    }
    out
}

#[cfg(test)]
mod tests;
