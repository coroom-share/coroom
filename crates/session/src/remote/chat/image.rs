mod arrival;
mod display;
mod pace;
mod rate;
mod room;
mod shelf;
mod turn;
mod vault;

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use coroom_codec::picture::{Format, Picture, probe};
use coroom_transport::proto::control::{CHAT_IMAGE_ID_LEN, CHAT_TAG_LEN, ChatImage};
use coroom_transport::proto::hex;

pub(crate) use arrival::open_announced;
pub use coroom_transport::proto::control::ChatImageFormat;
pub(crate) use pace::room_video;
pub use pace::{
    CHAT_IMAGE_RELAY_FLOOR_KBPS, CHAT_IMAGE_YIELD_QUEUE, image_ceiling_kbps,
    image_upload_ceiling_kbps,
};
pub(crate) use rate::ImageRate;
pub(crate) use room::{Images, Outgoing};
pub(crate) use shelf::Shelf;
pub(crate) use turn::{Turn, Turns};
pub(crate) use vault::Vault;

use super::ChatError;

pub const CHAT_IMAGE_RATE: usize = 8;

pub const CHAT_IMAGE_RATE_BYTES: usize = 32 << 20;

pub const CHAT_IMAGE_RATE_WINDOW: Duration = Duration::from_secs(60);

pub const CHAT_IMAGE_HOST_STORE: usize = 64 << 20;

pub const CHAT_IMAGE_STORE: usize = 96 << 20;

pub const CHAT_IMAGE_UPLOADS_WAITING: usize = 2;

pub const CHAT_IMAGE_UPLOAD_EXPIRY: Duration = Duration::from_secs(60);

pub const CHAT_IMAGE_AUTO_HISTORY: usize = 8;

pub const CHAT_IMAGE_STREAMS: usize = 3;

pub const CHAT_IMAGE_STALL: Duration = Duration::from_secs(20);

pub const CHAT_IMAGE_PROGRESS_PERIOD: Duration = Duration::from_millis(100);

pub const CHAT_IMAGE_TRANSFER_DEADLINE: Duration = Duration::from_secs(900);

pub const CHAT_IMAGE_PACE_PERIOD: Duration = Duration::from_millis(100);

pub(crate) type ImageId = [u8; CHAT_IMAGE_ID_LEN];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChatImageId(pub [u8; CHAT_IMAGE_ID_LEN]);

impl fmt::Display for ChatImageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hex::encode(&self.0))
    }
}

impl FromStr for ChatImageId {
    type Err = ChatError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        hex::decode_array(text)
            .map(ChatImageId)
            .ok_or(ChatError::ImageInvalid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChatPreview {
    pub width: u8,
    pub height: u8,
    pub rgb: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChatPicture {
    pub id: ChatImageId,
    pub format: ChatImageFormat,
    pub width: u16,
    pub height: u16,
    pub bytes: u32,
    pub preview: ChatPreview,
}

impl ChatPicture {
    pub fn label(&self) -> String {
        format!(
            "[image {} {}x{} {} KB {}]",
            self.format,
            self.width,
            self.height,
            self.bytes.div_ceil(1024),
            self.id
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChatImageState {
    Sending { sent: u32, total: u32 },
    Waiting,
    Fetching { received: u32, total: u32 },
    Ready,
    Failed(ChatImageFailure),
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChatImageFailure {
    Send,
    Fetch,
    Invalid,
}

pub(crate) fn wire_format(format: Format) -> ChatImageFormat {
    match format {
        Format::Jpeg => ChatImageFormat::Jpeg,
        Format::Png => ChatImageFormat::Png,
        Format::Gif => ChatImageFormat::Gif,
    }
}

pub(crate) fn is_announced(image: &ChatImage, plain: &[u8]) -> bool {
    probe(plain).is_ok_and(|(format, width, height)| {
        wire_format(format) == image.format && (width, height) == (image.width, image.height)
    })
}

pub(crate) fn wire_image(picture: &Picture, id: ImageId, key: [u8; 32]) -> ChatImage {
    ChatImage {
        id,
        key,
        format: wire_format(picture.format),
        width: picture.width,
        height: picture.height,
        sealed_len: (picture.bytes.len() + CHAT_TAG_LEN) as u32,
        preview_width: picture.preview.width,
        preview_height: picture.preview.height,
        preview: picture.preview.rgb.clone(),
    }
}

pub fn check_picture(picture: &Picture) -> Result<(), ChatError> {
    let format = wire_format(picture.format);
    if picture.bytes.len() > format.max_bytes() {
        return Err(ChatError::ImageTooLarge {
            bytes: picture.bytes.len(),
        });
    }
    let image = wire_image(picture, [0; CHAT_IMAGE_ID_LEN], [0; 32]);
    if !image.within_limits() || !is_announced(&image, &picture.bytes) {
        return Err(ChatError::ImageInvalid);
    }
    Ok(())
}

pub(crate) fn picture_of(image: &ChatImage) -> ChatPicture {
    ChatPicture {
        id: ChatImageId(image.id),
        format: image.format,
        width: image.width,
        height: image.height,
        bytes: image.sealed_len.saturating_sub(CHAT_TAG_LEN as u32),
        preview: ChatPreview {
            width: image.preview_width,
            height: image.preview_height,
            rgb: image.preview.clone(),
        },
    }
}

#[cfg(test)]
mod tests;
