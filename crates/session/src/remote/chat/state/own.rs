use std::time::Instant;

use super::super::ChatError;
use super::super::image::ImageId;
use super::ChatState;

impl ChatState {
    pub(crate) fn can_send(&mut self, now: Instant) -> Result<(), ChatError> {
        if self.ring.epoch().is_none() {
            return Err(ChatError::NoKeys);
        }
        self.own_rate.check(now).map_err(ChatError::too_fast)
    }

    pub(crate) fn own_image_rate(&mut self, now: Instant, bytes: usize) -> Result<(), ChatError> {
        self.own_images
            .try_record(now, bytes)
            .map_err(ChatError::too_many_images)
    }

    pub(crate) fn hold_own_image(
        &mut self,
        now: Instant,
        id: ImageId,
        bytes: usize,
    ) -> Result<(), ChatError> {
        self.own_images
            .try_hold(now, id, bytes)
            .map_err(ChatError::too_many_images)
    }

    pub(crate) fn settle_own_image(&mut self, now: Instant, id: &ImageId, left: bool) {
        if left {
            self.own_images.settle(now, id);
        } else {
            self.own_images.release(id);
        }
    }
}
