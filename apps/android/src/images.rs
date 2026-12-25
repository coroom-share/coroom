mod outbox;
mod pixels;
mod reels;
mod view;

pub use outbox::{Outbox, TRAY_MAX, Taken};
pub use pixels::{argb, premultiply, straighten};
pub use reels::{Opened, Reels};
pub use view::{line_image, own_image, progress};

use coroom_session::codec::picture::{Picture, PictureError, prepare, prepare_rgba};

use crate::sentence::{self, Failure};

pub const UNDECODED: &str = "this image needs the platform decoder";
pub const UNDECODED_CODE: &str = "image_undecoded";

const GIF_MAGIC: &[u8] = b"GIF8";

pub fn from_file(source: &[u8]) -> Result<Picture, Failure> {
    let gif = source.starts_with(GIF_MAGIC);
    prepare(source).map_err(|err| {
        let sentence = sentence::picture(&err, gif);
        if gif || err == PictureError::Encode {
            return Failure::new(sentence, format!("{err:?}"));
        }
        tracing::info!(error = ?err, "a picked image goes to the platform decoder");
        Failure::new(sentence, UNDECODED)
    })
}

pub fn from_pixels(width: u32, height: u32, rgba: &mut [u8]) -> Result<Picture, Failure> {
    straighten(rgba);
    prepare_rgba(width, height, rgba)
        .map_err(|err| Failure::new(sentence::picture(&err, false), format!("{err:?}")))
}

#[cfg(test)]
mod tests;
