mod chat;
mod datagram;
mod message;
mod peer;
mod video;

pub use chat::{
    CHAT_ANIMATION_MAX_BYTES, CHAT_ANIMATION_MAX_PIXELS, CHAT_ENTRY_MAX_BYTES, CHAT_HISTORY_MAX,
    CHAT_HISTORY_SEALED_MAX, CHAT_IMAGE_ENTRY_MAX_BYTES, CHAT_IMAGE_ID_LEN, CHAT_IMAGE_KEY_LEN,
    CHAT_IMAGE_MAX_BYTES, CHAT_IMAGE_MAX_PIXELS, CHAT_IMAGE_MAX_SIDE, CHAT_MESSAGE_SEALED_MAX,
    CHAT_PREVIEW_MAX_BYTES, CHAT_PREVIEW_MAX_SIDE, CHAT_TAG_LEN, CHAT_TEXT_MAX_BYTES,
    CHAT_TEXT_MAX_CHARS, ChatEntry, ChatImage, ChatImageFormat, SealedChat,
    chat_text_within_limits,
};
pub use datagram::{
    control_datagram, control_datagram_tagged, is_control_datagram, parse_control_datagram,
    parse_control_datagram_tagged,
};
pub use message::ControlMessage;
pub use peer::{
    Feedback, Hello, MEMBER_NAME_MAX, MEMBERS_MAX, Member, PAD_REASON_MAX, PadState, Role,
    display_text,
};
pub use video::{
    Capabilities, Chroma, Codec, ColorMatrix, ColorRange, ColorSpace, ColorTransfer, DecoderBackend,
};

pub const CURSOR_MAX_HZ: u32 = 125;

pub const CURSOR_MAX_SIDE: u16 = 256;
