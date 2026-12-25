use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageEncoder};

use super::samples::Sample;

const SIGNATURE: usize = 8;

pub const SECRET: &[u8] = b"latitude 0.0000 longitude 0.0000 admin@example.com";

pub fn png(sample: &Sample) -> Vec<u8> {
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(
            &sample.rgba,
            sample.width,
            sample.height,
            ExtendedColorType::Rgba8,
        )
        .expect("encoded");
    out
}

pub fn jpeg(sample: &Sample) -> Vec<u8> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 95)
        .write_image(
            &sample.rgb(),
            sample.width,
            sample.height,
            ExtendedColorType::Rgb8,
        )
        .expect("encoded");
    out
}

pub fn webp(sample: &Sample) -> Vec<u8> {
    webp_with(sample, b"profile".to_vec(), 1)
}

pub fn webp_with(sample: &Sample, profile: Vec<u8>, orientation: u16) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = WebPEncoder::new_lossless(&mut out);
    encoder
        .set_icc_profile(profile)
        .and_then(|()| encoder.set_exif_metadata(tiff(orientation)))
        .expect("metadata");
    encoder
        .write_image(
            &sample.rgba,
            sample.width,
            sample.height,
            ExtendedColorType::Rgba8,
        )
        .expect("encoded");
    out
}

pub fn tiff(orientation: u16) -> Vec<u8> {
    let mut out = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    out.extend(orientation.to_le_bytes());
    out.extend([0; 6]);
    out
}

pub fn exif(orientation: u16) -> Vec<u8> {
    [b"Exif\0\0".to_vec(), tiff(orientation)].concat()
}

pub fn chunk(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let crc = kind.iter().chain(body).fold(!0, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc: u32, _| {
            (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
        })
    });
    [
        &(body.len() as u32).to_be_bytes()[..],
        kind,
        body,
        &(!crc).to_be_bytes(),
    ]
    .concat()
}

pub fn png_with(mut file: Vec<u8>, chunks: &[Vec<u8>]) -> Vec<u8> {
    let after_header = SIGNATURE + 25;
    file.splice(after_header..after_header, chunks.concat());
    file
}

pub fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
    [
        &[0xff, marker][..],
        &(body.len() as u16 + 2).to_be_bytes(),
        body,
    ]
    .concat()
}

pub fn jpeg_with(mut file: Vec<u8>, segments: &[Vec<u8>]) -> Vec<u8> {
    file.splice(2..2, segments.concat());
    file
}

pub fn reframed(mut jpeg: Vec<u8>, marker: u8, (width, height): (u16, u16)) -> Vec<u8> {
    let frame = jpeg.windows(2).position(|pair| pair == [0xff, 0xc0]);
    let frame = frame.expect("a frame header");
    jpeg[frame + 1] = marker;
    jpeg[frame + 5..frame + 7].copy_from_slice(&height.to_be_bytes());
    jpeg[frame + 7..frame + 9].copy_from_slice(&width.to_be_bytes());
    jpeg
}

pub fn chunk_names(png: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    let mut at = SIGNATURE;
    while at < png.len() {
        let length = u32::from_be_bytes([0, 1, 2, 3].map(|byte| png[at + byte])) as usize;
        names.push(String::from_utf8_lossy(&png[at + 4..at + 8]).into_owned());
        at += length + 12;
    }
    names.dedup();
    names
}

pub fn markers(jpeg: &[u8]) -> Vec<u8> {
    let mut found = Vec::new();
    let mut at = 2;
    while found.last() != Some(&0xda) {
        found.push(jpeg[at + 1]);
        at += 2 + usize::from(u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]));
    }
    found.dedup();
    found
}
