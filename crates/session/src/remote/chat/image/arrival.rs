use std::fmt;

use coroom_transport::crypto::chat::open_image;
use coroom_transport::proto::control::ChatImage;

use super::is_announced;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mismatch {
    Size,
    Key,
    Picture,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Mismatch::Size => "its image is not the size it says",
            Mismatch::Key => "its image does not open with its key",
            Mismatch::Picture => "its image is not the picture it says",
        })
    }
}

pub(crate) fn open_announced(image: &ChatImage, sealed: &[u8]) -> Result<Vec<u8>, Mismatch> {
    if sealed.len() != image.sealed_len as usize {
        return Err(Mismatch::Size);
    }
    let plain = open_image(&image.key, &image.id, sealed).map_err(|_| Mismatch::Key)?;
    if !is_announced(image, &plain) {
        return Err(Mismatch::Picture);
    }
    Ok(plain)
}
