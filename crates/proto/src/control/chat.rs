mod image;

use serde::{Deserialize, Serialize};

use super::MEMBER_NAME_MAX;

pub use image::{
    CHAT_ANIMATION_MAX_BYTES, CHAT_ANIMATION_MAX_PIXELS, CHAT_IMAGE_ENTRY_MAX_BYTES,
    CHAT_IMAGE_ID_LEN, CHAT_IMAGE_KEY_LEN, CHAT_IMAGE_MAX_BYTES, CHAT_IMAGE_MAX_PIXELS,
    CHAT_IMAGE_MAX_SIDE, CHAT_PREVIEW_MAX_BYTES, CHAT_PREVIEW_MAX_SIDE, ChatImage, ChatImageFormat,
};

pub const CHAT_TEXT_MAX_CHARS: usize = 2000;

pub const CHAT_TEXT_MAX_BYTES: usize = 8000;

pub const CHAT_HISTORY_MAX: usize = 50;

pub const CHAT_TAG_LEN: usize = 16;

pub const CHAT_ENTRY_MAX_BYTES: usize =
    CHAT_TEXT_MAX_BYTES + MEMBER_NAME_MAX + 32 + CHAT_IMAGE_ENTRY_MAX_BYTES;

pub const CHAT_MESSAGE_SEALED_MAX: usize = CHAT_ENTRY_MAX_BYTES + CHAT_TAG_LEN;

pub const CHAT_HISTORY_SEALED_MAX: usize =
    CHAT_HISTORY_MAX * CHAT_ENTRY_MAX_BYTES + 8 + CHAT_TAG_LEN;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedChat {
    pub epoch: u64,
    pub sender_leaf: u32,
    pub counter: u64,
    pub ciphertext: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatEntry {
    pub guest: u32,
    pub leaf: u32,
    pub name: String,
    pub text: String,
    pub at_unix_ms: u64,
    pub image: Option<ChatImage>,
}

impl ChatEntry {
    pub fn within_limits(&self) -> bool {
        self.name.len() <= MEMBER_NAME_MAX
            && chat_text_within_limits(&self.text)
            && self.image.as_ref().is_none_or(ChatImage::within_limits)
    }

    pub fn history_within_limits(entries: &[ChatEntry]) -> bool {
        entries.len() <= CHAT_HISTORY_MAX && entries.iter().all(ChatEntry::within_limits)
    }
}

pub fn chat_text_within_limits(text: &str) -> bool {
    text.len() <= CHAT_TEXT_MAX_BYTES && text.chars().count() <= CHAT_TEXT_MAX_CHARS
}
