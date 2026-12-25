use std::sync::Arc;
use std::sync::atomic::Ordering;

use coroom_transport::proto::control::{ChatEntry, ChatImage, SealedChat};
use coroom_transport::quic::ControlSender;
use tracing::debug;

use super::ctx::HostCtx;
use crate::GuestId;
use crate::remote::SessionWarning;
use crate::remote::chat::image::picture_of;
use crate::remote::chat::{ChatAuthor, ChatLine};
use crate::remote::{SessionEvent, lock};

fn chat_line(entry: ChatEntry, own: bool) -> ChatLine {
    ChatLine {
        author: ChatAuthor {
            guest: entry.guest,
            leaf: entry.leaf,
            name: entry.name,
        },
        text: entry.text,
        at_unix_ms: entry.at_unix_ms,
        own,
        image: entry.image.as_ref().map(picture_of),
    }
}

impl HostCtx {
    pub(super) fn chat_image_from_host(
        &self,
        text: String,
        image: ChatImage,
        sealed: Arc<Vec<u8>>,
    ) {
        self.post_own(text, Some((image, sealed)));
    }

    pub(super) fn chat_from_host(&self, text: String) {
        self.post_own(text, None);
    }

    fn post_own(&self, text: String, image: Option<(ChatImage, Arc<Vec<u8>>)>) {
        let leaf = self.core.host_leaf.load(Ordering::Acquire);
        let mut chat = lock(&self.core.chat);
        if let Some((image, sealed)) = &image {
            self.keep_image(image, sealed);
        }
        let entry = ChatEntry {
            guest: 0,
            leaf,
            name: String::new(),
            text,
            at_unix_ms: 0,
            image: image.map(|(image, _)| image),
        };
        match chat.post(entry, leaf) {
            Ok((message, entry)) => {
                self.broadcast(&message);
                self.core
                    .emit(SessionEvent::ChatMessage(chat_line(entry.clone(), true)));
                self.image_posted(&chat, &entry);
            }
            Err(err) => {
                drop(chat);
                self.core.warn_with(SessionWarning::ChatSendFailed, err);
            }
        }
    }

    pub(super) async fn chat_from_guest(&self, guest: GuestId, sealed: &SealedChat) {
        let Some((leaf, name, member)) = lock(&self.core.guests)
            .get(&guest)
            .map(|status| (status.leaf, status.name.clone(), status.public_key))
        else {
            return;
        };
        let opened = lock(&self.core.chat).open_from_guest(guest.0, leaf, &name, sealed);
        let accepted = match opened {
            Ok(entry) => self.take_upload(guest, member, entry).await,
            Err(reason) => Err(reason),
        };
        if let Err(reason) = accepted.and_then(|(entry, upload)| self.post_guest(entry, upload)) {
            debug!(guest = guest.0, %reason, "chat message discarded");
            self.core.emit(SessionEvent::ChatRejected {
                reason: format!("the one from {name} (guest {}): {reason}", guest.0),
            });
        }
    }

    fn post_guest(&self, entry: ChatEntry, upload: Option<Arc<Vec<u8>>>) -> Result<(), String> {
        let own_leaf = self.core.host_leaf.load(Ordering::Acquire);
        let mut chat = lock(&self.core.chat);
        if let (Some(image), Some(sealed)) = (&entry.image, &upload) {
            self.keep_image(image, sealed);
        }
        let (message, entry) = chat.post(entry, own_leaf)?;
        self.broadcast(&message);
        self.core
            .emit(SessionEvent::ChatMessage(chat_line(entry.clone(), false)));
        self.image_posted(&chat, &entry);
        Ok(())
    }

    pub(super) fn chat_clear(&self) {
        let own_leaf = self.core.host_leaf.load(Ordering::Acquire);
        let mut chat = lock(&self.core.chat);
        match chat.clear(own_leaf) {
            Ok(message) => {
                self.broadcast(&message);
                lock(&self.core.images.vault).clear();
                self.core.emit(SessionEvent::ChatCleared);
            }
            Err(err) => {
                drop(chat);
                self.core.warn_with(SessionWarning::ChatClearFailed, err);
            }
        }
    }

    pub(super) fn send_chat_history(&self, guest: GuestId, control: &ControlSender) {
        let own_leaf = self.core.host_leaf.load(Ordering::Acquire);
        let mut chat = lock(&self.core.chat);
        match chat.history_message(own_leaf) {
            Ok(message) => {
                let _ = control.send(&message);
            }
            Err(err) => debug!(guest = guest.0, %err, "chat history not sent"),
        }
    }
}
