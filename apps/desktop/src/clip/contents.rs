use std::path::{Path, PathBuf};

use coroom_session::codec::picture::{SOURCE_MAX_BYTES, is_animation};

use super::Offered;

mod dib;
#[cfg(test)]
mod tests;

pub(super) const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "jfif", "webp", "gif"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Gif,
    Png,
    Bitmap,
}

pub(super) trait Contents {
    fn files(&self) -> Vec<PathBuf>;

    fn writing(&self) -> String;

    fn copies(&self, format: Format) -> impl Iterator<Item = Vec<u8>>;
}

pub(super) fn offered(contents: impl Contents) -> Vec<Offered> {
    let files = contents.files();
    if !files.iter().any(|file| is_picture(file))
        && let Some(picture) = picture(contents)
    {
        return vec![picture];
    }
    files.into_iter().map(Offered::File).collect()
}

fn picture(contents: impl Contents) -> Option<Offered> {
    if contents.writing().contains(char::is_alphanumeric) {
        return None;
    }
    let copy = |format, usable: fn(&[u8]) -> bool| {
        contents.copies(format).find(|bytes| {
            let (usable, size) = (usable(bytes), bytes.len());
            if !usable {
                let start = &bytes[..size.min(20)];
                tracing::info!(?format, size, ?start, "clipboard data not used");
            }
            usable
        })
    };
    if let Some(bytes) = copy(Format::Gif, is_animation).or_else(|| copy(Format::Png, fits)) {
        return Some(Offered::Encoded(bytes));
    }
    let bitmap = copy(Format::Bitmap, dib::is_whole)?;
    drop(contents);
    dib::decode(&bitmap)
}

fn fits(encoded: &[u8]) -> bool {
    encoded.len() <= SOURCE_MAX_BYTES
}

fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        PICTURES
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
}
