use coroom_session::codec::picture::PictureError;

use super::Sentence;

pub fn picture(err: &PictureError, animation: bool) -> Sentence {
    Sentence::new(match (err, animation) {
        (PictureError::TooLarge, true) => "image_animation_too_large",
        (PictureError::TooLarge, false) => "chat_error_image_too_large",
        (PictureError::Encode, _) => "chat_error_image_invalid",
        (PictureError::Unsupported | PictureError::Corrupt, _) => "image_unreadable",
    })
}
