use coroom_session::codec::picture::{Format, Picture, Preview, preview_rgba};
use coroom_session::remote::{ChatImageFormat, ChatImageState, ChatPicture};

use super::pixels::argb;
use crate::events::{ChatImage, ImagePreview, ImageProgress};

const PREVIEW_SIDE: u32 = 32;

fn blurred(preview: &Preview) -> ImagePreview {
    let pixels = preview_rgba(preview, PREVIEW_SIDE);
    ImagePreview {
        width: pixels.width,
        height: pixels.height,
        argb: argb(&pixels.rgba),
    }
}

pub fn own_image(id: String, picture: &Picture, state: &'static str) -> ChatImage {
    ChatImage {
        id,
        format: match picture.format {
            Format::Jpeg => "jpeg",
            Format::Png => "png",
            Format::Gif => "gif",
        },
        width: picture.width,
        height: picture.height,
        preview: blurred(&picture.preview),
        progress: ImageProgress::at(state),
    }
}

pub fn line_image(picture: &ChatPicture) -> ChatImage {
    ChatImage {
        id: picture.id.to_string(),
        format: match picture.format {
            ChatImageFormat::Jpeg => "jpeg",
            ChatImageFormat::Png => "png",
            ChatImageFormat::Gif => "gif",
        },
        width: picture.width,
        height: picture.height,
        preview: blurred(&Preview {
            width: picture.preview.width,
            height: picture.preview.height,
            rgb: picture.preview.rgb.clone(),
        }),
        progress: ImageProgress::at("waiting"),
    }
}

pub fn progress(state: ChatImageState) -> ImageProgress {
    let (state, done, total) = match state {
        ChatImageState::Sending { sent, total } => ("sending", sent, total),
        ChatImageState::Fetching { received, total } => ("fetching", received, total),
        ChatImageState::Waiting => return ImageProgress::at("waiting"),
        ChatImageState::Ready => return ImageProgress::at("ready"),
        ChatImageState::Failed(_) => return ImageProgress::at("failed"),
        ChatImageState::Gone => return ImageProgress::at("gone"),
    };
    ImageProgress { state, done, total }
}
