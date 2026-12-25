use std::sync::Arc;
use std::time::Instant;

use coroom_transport::proto::control::{ChatEntry, ChatImage};

use super::ctx::HostCtx;
use crate::GuestId;
use crate::remote::chat::ChatState;
use crate::remote::chat::image::{ChatImageState, ImageId, open_announced};
use crate::remote::lock;

type Accepted = (ChatEntry, Option<Arc<Vec<u8>>>);

impl HostCtx {
    pub(super) async fn take_upload(
        &self,
        guest: GuestId,
        member: [u8; 32],
        entry: ChatEntry,
    ) -> Result<Accepted, String> {
        let now = Instant::now();
        let upload = entry
            .image
            .as_ref()
            .and_then(|image| lock(&self.core.images.vault).claim(guest.0, image.id, now));
        lock(&self.core.chat).count_from_guest(guest.0, member, &entry, now)?;
        let Some(image) = entry.image.clone() else {
            return Ok((entry, None));
        };
        let sealed = upload.ok_or_else(|| "its image never arrived".to_owned())?;
        let arrived = Arc::clone(&sealed);
        let check = move || open_announced(&image, &arrived).map(drop);
        match tokio::task::spawn_blocking(check).await {
            Ok(Ok(())) => Ok((entry, Some(sealed))),
            Ok(Err(mismatch)) => Err(mismatch.to_string()),
            Err(_) => Err("its image could not be checked".to_owned()),
        }
    }

    pub(super) fn keep_image(&self, image: &ChatImage, sealed: &Arc<Vec<u8>>) {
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
