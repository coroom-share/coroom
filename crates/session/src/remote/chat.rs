mod error;
mod events;
pub mod image;
mod rate;
mod state;
mod text;
mod wire;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use error::ChatError;
pub(crate) use events::{install_guest_key, on_host_message, send_own};
pub use image::{
    ChatImageFailure, ChatImageFormat, ChatImageId, ChatImageState, ChatPicture, ChatPreview,
};
pub(crate) use state::ChatState;
pub use text::{validate_caption, validate_text};
pub(crate) use wire::kind_of;

pub const CHAT_RATE_MESSAGES: usize = 10;

pub const CHAT_RATE_WINDOW: Duration = Duration::from_secs(10);

pub const CHAT_ECHO_EXPIRY: Duration = Duration::from_secs(20);

pub const CHAT_PENDING_MAX: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChatAuthor {
    pub guest: u32,
    pub leaf: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChatLine {
    pub author: ChatAuthor,
    pub text: String,
    pub at_unix_ms: u64,
    pub own: bool,
    pub image: Option<ChatPicture>,
}

impl std::fmt::Display for ChatLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let who = match (self.author.name.as_str(), self.own) {
            ("", true) => "You",
            ("", false) => "Host",
            (name, _) => name,
        };
        match (&self.image, self.text.as_str()) {
            (None, text) => write!(f, "{who}: {text}"),
            (Some(image), "") => write!(f, "{who}: {}", image.label()),
            (Some(image), text) => write!(f, "{who}: {} {text}", image.label()),
        }
    }
}

pub(crate) fn unix_ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

#[cfg(test)]
mod tests;
