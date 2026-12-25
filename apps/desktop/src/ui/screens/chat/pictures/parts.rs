use std::time::Duration;

use coroom_session::codec::picture::{self, Pixels, Player, Preview};
use iced_core::image::{Allocation, Handle};
use image::{ImageBuffer, Rgba, imageops};

pub use coroom_session::codec::picture::{Format, Picture, PictureError};
pub use coroom_session::remote::chat::image::CHAT_IMAGE_AUTO_HISTORY;
pub use coroom_session::remote::{
    ChatImageFailure, ChatImageFormat, ChatImageId, ChatImageState, ChatPicture, ChatPreview,
};

pub use crate::clip::{DropEvent, LoadError, Offered};

const BLUR_SIDE: u32 = 96;

const SMALL_SIDE: u32 = 128;

const BACKING: u32 = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Still {
    pub width: u32,
    pub height: u32,
    pub handle: Handle,
    pub small: Option<Handle>,
    pub allocation: Option<Allocation>,
}

impl Still {
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self {
            width,
            height,
            handle: Handle::from_rgba(width, height, rgba),
            small: None,
            allocation: None,
        }
    }

    pub fn thumb(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        let small = smaller(width, height, &rgba);
        Self {
            small,
            ..Self::from_rgba(width, height, rgba)
        }
    }

    pub fn for_tile(&self, side: f32, density: f32) -> &Handle {
        let small = self.small.as_ref();
        let small = small.filter(|_| side * density <= SMALL_SIDE as f32);
        small.unwrap_or(&self.handle)
    }

    pub fn bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }
}

fn smaller(width: u32, height: u32, rgba: &[u8]) -> Option<Handle> {
    let short = width.min(height);
    let image = ImageBuffer::<Rgba<u8>, _>::from_raw(width, height, rgba)?;
    (short > SMALL_SIDE).then(|| {
        let side = |value: u32| value * SMALL_SIDE / short;
        let small = imageops::thumbnail(&image, side(width), side(height));
        Handle::from_rgba(small.width(), small.height(), small.into_raw())
    })
}

fn backed(mut rgba: Vec<u8>) -> Vec<u8> {
    let (pixels, _) = rgba.as_chunks_mut::<4>();
    for [red, green, blue, alpha] in pixels.iter_mut().filter(|pixel| pixel[3] < u8::MAX) {
        let over = u32::from(*alpha);
        for channel in [red, green, blue] {
            let mixed = u32::from(*channel) * over + BACKING * (255 - over);
            *channel = ((mixed + 127) / 255) as u8;
        }
        *alpha = u8::MAX;
    }
    rgba
}

impl From<Pixels> for Still {
    fn from(pixels: Pixels) -> Self {
        Self::from_rgba(pixels.width, pixels.height, backed(pixels.rgba))
    }
}

pub struct Film(Player);

impl Film {
    pub fn open(bytes: std::sync::Arc<Vec<u8>>, side: u32) -> Result<Self, PictureError> {
        Player::open(bytes, Some(side)).map(Self)
    }

    pub fn next_frame(&mut self) -> Result<(Still, Duration), PictureError> {
        let frame = self.0.next_frame()?;
        Ok((frame.pixels.into(), frame.delay))
    }
}

pub fn decode(bytes: &[u8], side: u32) -> Result<Still, PictureError> {
    picture::decode(bytes, Some(side)).map(Still::from)
}

pub fn thumb(bytes: &[u8], side: u32) -> Result<Still, PictureError> {
    let pixels = picture::decode(bytes, Some(side))?;
    let rgba = backed(pixels.rgba);
    Ok(Still::thumb(pixels.width, pixels.height, rgba))
}

pub fn blurred(preview: &ChatPreview) -> Still {
    let preview = Preview {
        width: preview.width,
        height: preview.height,
        rgb: preview.rgb.clone(),
    };
    picture::preview_rgba(&preview, BLUR_SIDE).into()
}

pub fn is_animated(picture: &ChatPicture) -> bool {
    picture.format == ChatImageFormat::Gif
}
