use std::borrow::Cow;
use std::fmt;

mod animation;
mod canvas;
mod colour;
mod encode;
mod film;
mod frames;
mod limits;
mod lzw;
mod player;
mod preview;
mod probe;
mod raster;
mod received;
mod scale;
mod sink;
mod source;
#[cfg(test)]
mod tests;
mod weight;

pub use limits::SOURCE_MAX_BYTES;
pub use player::{Frame, Player};
pub use preview::preview_rgba;
pub use probe::probe;
pub use received::decode;

use limits::SOURCE_MAX_PIXELS;
use raster::Raster;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    Gif,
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
    prepare_within(source, SOURCE_MAX_PIXELS)
}

pub fn prepare_within(source: &[u8], most_pixels: u32) -> Result<Picture, PictureError> {
    if source.len() > SOURCE_MAX_BYTES {
        Err(PictureError::TooLarge)
    } else if frames::is_gif(source) {
        animation::prepare(source, most_pixels)
    } else {
        encode::still(source::read(source, most_pixels)?)
    }
}

pub fn is_animation(source: &[u8]) -> bool {
    frames::moves(source)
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
