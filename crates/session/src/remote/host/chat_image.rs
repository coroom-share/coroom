use std::sync::Arc;

use coroom_transport::crypto::chat::open_image;
use coroom_transport::proto::control::{ChatEntry, ChatImage};

use super::ctx::HostCtx;
use crate::GuestId;
use crate::remote::chat::ChatState;
use crate::remote::chat::image::{ChatImageState, ImageId, is_announced};
use crate::remote::lock;

impl HostCtx {
    pub(super) fn take_upload(&self, guest: GuestId, entry: &ChatEntry) -> Result<(), String> {
        let Some(image) = &entry.image else {
            return Ok(());
        };
        let mut vault = lock(&self.core.images.vault);
        let sealed = vault
            .claim(guest.0, image.id)
            .ok_or_else(|| "its image never arrived".to_owned())?;
        if sealed.len() != image.sealed_len as usize {
            return Err("its image is not the size it says".to_owned());
        }
        let plain = open_image(&image.key, &image.id, &sealed)
            .map_err(|_| "its image does not open with its key".to_owned())?;
        if !is_announced(image, &plain) {
            return Err("its image is not the picture it says".to_owned());
        }
        let dropped = vault.keep(image.id, image.key, sealed);
        drop(vault);
        self.images_dropped(dropped);
        Ok(())
    }

    pub(super) fn keep_own_image(&self, image: &ChatImage, sealed: &Arc<Vec<u8>>) {
        let dropped = lock(&self.core.images.vault).keep(image.id, image.key, Arc::clone(sealed));
        self.images_dropped(dropped);
    }

    fn images_dropped(&self, dropped: Vec<ImageId>) {
        self.core
            .image_states(dropped.into_iter().map(|id| (id, ChatImageState::Gone)));
    }

    pub(super) fn image_posted(&self, chat: &ChatState, entry: &ChatEntry) {
        let dropped = lock(&self.core.images.vault).keep_only(&chat.image_ids());
        self.images_dropped(dropped);
        if let Some(image) = &entry.image {
            self.core.image_states([(image.id, ChatImageState::Ready)]);
        }
    }
}
