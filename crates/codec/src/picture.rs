use std::borrow::Cow;
use std::fmt;

mod encode;
mod limits;
mod preview;
mod raster;
mod received;
mod scale;
mod source;
#[cfg(test)]
mod tests;

pub use preview::preview_rgba;
pub use received::{decode, probe};

use raster::Raster;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: Format,
    pub width: u16,
    pub height: u16,
    pub bytes: Vec<u8>,
    pub preview: Preview,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub width: u8,
    pub height: u8,
    pub rgb: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureError {
    Unsupported,
    TooLarge,
    Corrupt,
    Encode,
}

impl fmt::Display for PictureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PictureError::Unsupported => "the picture format is not supported",
            PictureError::TooLarge => "the picture is too large",
            PictureError::Corrupt => "the picture is damaged",
            PictureError::Encode => "the picture could not be encoded",
        })
    }
}

impl std::error::Error for PictureError {}

pub fn prepare(source: &[u8]) -> Result<Picture, PictureError> {
    encode::still(source::read(source)?)
}

pub fn prepare_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Picture, PictureError> {
    let raster = Raster {
        width,
        height,
        alpha: true,
        data: Cow::Borrowed(rgba),
    };
    encode::still(source::shape(raster)?)
}
