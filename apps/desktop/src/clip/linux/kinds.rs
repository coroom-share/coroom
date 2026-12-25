use std::path::PathBuf;

use image::ImageFormat;

use crate::ui::sound::file_uri_to_path;

pub const KEYS: [&str; 2] = [
    "application/vnd.portal.filetransfer",
    "application/vnd.portal.files",
];

pub const LISTS: [&str; 1] = ["text/uri-list"];

pub const PICTURES: [&str; 6] = [
    "application/octet-stream",
    "image/gif",
    "image/png",
    "image/webp",
    "image/jpeg",
    "image/bmp",
];

pub const ADMITTED: [ImageFormat; 4] = [
    ImageFormat::Png,
    ImageFormat::Jpeg,
    ImageFormat::WebP,
    ImageFormat::Gif,
];

pub const TEXTS: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

const LONGEST_KEY: usize = 1024;

pub fn among<'a>(wanted: &'a [&str], offered: &'a [String]) -> impl Iterator<Item = &'a str> {
    wanted.iter().flat_map(move |kind| {
        offered
            .iter()
            .filter(move |offer| {
                offer
                    .strip_prefix(kind)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(";name="))
            })
            .map(String::as_str)
    })
}

pub fn listed(list: &[u8]) -> Vec<PathBuf> {
    list.split(|byte| matches!(byte, b'\r' | b'\n' | 0))
        .filter(|line| !line.starts_with(b"#"))
        .filter_map(|line| std::str::from_utf8(line).ok())
        .filter_map(file_uri_to_path)
        .collect()
}

pub fn key(sent: &[u8]) -> Option<String> {
    let sent = sent.split(|byte| *byte == 0).next()?;
    let key = String::from_utf8_lossy(sent).trim().to_owned();
    (1..=LONGEST_KEY).contains(&key.len()).then_some(key)
}
