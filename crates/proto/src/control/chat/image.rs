use std::fmt;

use serde::{Deserialize, Serialize};

use super::CHAT_TAG_LEN;

pub const CHAT_IMAGE_ID_LEN: usize = 16;

pub const CHAT_IMAGE_KEY_LEN: usize = 32;

pub const CHAT_IMAGE_MAX_BYTES: usize = 2 << 20;

pub const CHAT_ANIMATION_MAX_BYTES: usize = 8 << 20;

pub const CHAT_IMAGE_MAX_PIXELS: u32 = 4 << 20;

pub const CHAT_ANIMATION_MAX_PIXELS: u32 = 2 << 20;

pub const CHAT_IMAGE_MAX_SIDE: u16 = 8192;

pub const CHAT_PREVIEW_MAX_SIDE: u8 = 16;

pub const CHAT_PREVIEW_MAX_BYTES: usize = 16 * 16 * 3;

pub const CHAT_IMAGE_ENTRY_MAX_BYTES: usize =
    CHAT_IMAGE_ID_LEN + CHAT_IMAGE_KEY_LEN + CHAT_PREVIEW_MAX_BYTES + 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChatImageFormat {
    Jpeg,
    Png,
    Gif,
}

impl ChatImageFormat {
    pub const ALL: [ChatImageFormat; 3] = [
        ChatImageFormat::Jpeg,
        ChatImageFormat::Png,
        ChatImageFormat::Gif,
    ];

    pub const fn animated(self) -> bool {
        matches!(self, ChatImageFormat::Gif)
    }

    pub const fn max_bytes(self) -> usize {
        if self.animated() {
            CHAT_ANIMATION_MAX_BYTES
        } else {
            CHAT_IMAGE_MAX_BYTES
        }
    }

    pub const fn max_pixels(self) -> u32 {
        if self.animated() {
            CHAT_ANIMATION_MAX_PIXELS
        } else {
            CHAT_IMAGE_MAX_PIXELS
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            ChatImageFormat::Jpeg => "jpg",
            ChatImageFormat::Png => "png",
            ChatImageFormat::Gif => "gif",
        }
    }
}

impl fmt::Display for ChatImageFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ChatImageFormat::Jpeg => "JPEG",
            ChatImageFormat::Png => "PNG",
            ChatImageFormat::Gif => "GIF",
        })
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatImage {
    pub id: [u8; CHAT_IMAGE_ID_LEN],
    pub key: [u8; CHAT_IMAGE_KEY_LEN],
    pub format: ChatImageFormat,
    pub width: u16,
    pub height: u16,
    pub sealed_len: u32,
    pub preview_width: u8,
    pub preview_height: u8,
    pub preview: Vec<u8>,
}

impl fmt::Debug for ChatImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChatImage")
            .field("id", &self.id)
            .field("format", &self.format)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("sealed_len", &self.sealed_len)
            .field("preview_width", &self.preview_width)
            .field("preview_height", &self.preview_height)
            .finish_non_exhaustive()
    }
}

impl ChatImage {
    pub fn within_limits(&self) -> bool {
        let sides = 1..=CHAT_IMAGE_MAX_SIDE;
        let preview_sides = 1..=CHAT_PREVIEW_MAX_SIDE;
        let pixels = u32::from(self.width) * u32::from(self.height);
        let sealed = self.sealed_len as usize;
        let preview = usize::from(self.preview_width) * usize::from(self.preview_height) * 3;
        sides.contains(&self.width)
            && sides.contains(&self.height)
            && pixels <= self.format.max_pixels()
            && sealed > CHAT_TAG_LEN
            && sealed <= self.format.max_bytes() + CHAT_TAG_LEN
            && preview_sides.contains(&self.preview_width)
            && preview_sides.contains(&self.preview_height)
            && self.preview.len() == preview
    }
}
