use std::sync::atomic::Ordering;
use std::time::Instant;

use std::sync::Arc;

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
            self.keep_own_image(image, sealed);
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

    pub(super) fn chat_from_guest(&self, guest: GuestId, sealed: &SealedChat) {
        let Some((leaf, name)) = lock(&self.core.guests)
            .get(&guest)
            .map(|status| (status.leaf, status.name.clone()))
        else {
            return;
        };
        let own_leaf = self.core.host_leaf.load(Ordering::Acquire);
        let mut chat = lock(&self.core.chat);
        let posted = chat
            .accept_from_guest(guest.0, leaf, &name, sealed, Instant::now())
            .and_then(|entry| self.take_upload(guest, &entry).map(|()| entry))
            .and_then(|entry| chat.post(entry, own_leaf));
        match posted {
            Ok((message, entry)) => {
                self.broadcast(&message);
                self.core
                    .emit(SessionEvent::ChatMessage(chat_line(entry.clone(), false)));
                self.image_posted(&chat, &entry);
            }
            Err(reason) => {
                drop(chat);
                debug!(guest = guest.0, %reason, "chat message discarded");
                self.core.emit(SessionEvent::ChatRejected {
                    reason: format!("the one from {name} (guest {}): {reason}", guest.0),
                });
            }
        }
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
