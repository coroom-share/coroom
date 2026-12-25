use coroom_session::codec::picture::Picture;

use super::*;
use crate::images::{self, Opened};

impl App {
    pub(super) fn call_image(self: &Arc<Self>, method: &str, text: &str) -> Result<Value, Failure> {
        let guest = self.guest().ok_or_else(|| Failure::unknown(NOT_IN_ROOM))?;
        match method {
            "retry_image" => guest.retry_image(args::<Key>(text)?.key),
            "remove_image" => guest.remove_image(args::<Key>(text)?.key),
            "fetch_image" => guest.fetch_image(&args::<ImageId>(text)?.id),
            _ => return Err(Failure::unknown(format!("unknown operation: {method}"))),
        }
        Ok(Value::Null)
    }

    fn add_picture(
        &self,
        key: u64,
        prepare: impl FnOnce() -> Result<Picture, Failure>,
    ) -> Result<Value, Failure> {
        let guest = self.guest().ok_or_else(|| Failure::unknown(NOT_IN_ROOM))?;
        guest.add_image(key, prepare()?)?;
        Ok(Value::Null)
    }

    pub fn add_image(&self, key: u64, source: &[u8]) -> String {
        answer(
            "add_image",
            self.add_picture(key, || images::from_file(source)),
        )
    }

    pub fn add_pixels(&self, key: u64, width: u32, height: u32, rgba: &mut [u8]) -> String {
        answer(
            "add_pixels",
            self.add_picture(key, || images::from_pixels(width, height, rgba)),
        )
    }

    pub fn open_image(&self, id: &str, max_side: u32, moving: bool) -> Option<Opened> {
        let bytes = self.image_bytes(id)?;
        let opened = if moving {
            self.reels.moving(bytes, max_side)
        } else {
            self.reels.still(&bytes, max_side)
        };
        opened
            .inspect_err(|err| tracing::warn!(error = ?err, "a chat image does not decode"))
            .ok()
    }

    pub fn next_frame(&self, image: u64, target: &mut [u8]) -> Option<Duration> {
        self.reels.next_into(image, target)
    }

    pub fn close_image(&self, image: u64) {
        self.reels.close(image);
    }

    pub fn image_bytes(&self, id: &str) -> Option<Arc<Vec<u8>>> {
        self.guest()?.image_bytes(id)
    }
}
