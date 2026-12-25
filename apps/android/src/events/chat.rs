use coroom_session::remote::ChatLine;
use serde::Serialize;

use crate::images;
use crate::sentence::Sentence;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chat {
    pub guest: u32,
    pub name: String,
    pub text: String,
    pub at_unix_ms: u64,
    pub own: bool,
    pub image: Option<ChatImage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatImage {
    pub id: String,
    pub format: &'static str,
    pub width: u16,
    pub height: u16,
    pub preview: ImagePreview,
    pub progress: ImageProgress,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImagePreview {
    pub width: u32,
    pub height: u32,
    pub argb: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ImageProgress {
    pub state: &'static str,
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutgoingImage {
    pub key: u64,
    pub text: String,
    pub at_unix_ms: u64,
    pub image: ChatImage,
    pub error: Option<Sentence>,
}

impl ImageProgress {
    pub fn at(state: &'static str) -> Self {
        ImageProgress {
            state,
            done: 0,
            total: 0,
        }
    }
}

impl From<&ChatLine> for Chat {
    fn from(line: &ChatLine) -> Self {
        Chat {
            guest: line.author.guest,
            name: line.author.name.clone(),
            text: line.text.clone(),
            at_unix_ms: line.at_unix_ms,
            own: line.own,
            image: line.image.as_ref().map(images::line_image),
        }
    }
}
