use std::time::Instant;

use coroom_transport::crypto::chat::{ChatCryptoError, ChatKind};
use coroom_transport::proto::codec;
use coroom_transport::proto::control::{ChatEntry, ChatImage, ControlMessage, SealedChat};

use super::super::image::picture_of;
use super::super::wire::{Opened, from_wire, sealed_max};
use super::super::{CHAT_PENDING_MAX, ChatAuthor, ChatError, ChatLine};
use super::ChatState;

impl ChatState {
    pub(crate) fn add_own_guest(&mut self, guest: u32) {
        self.own_guests.insert(guest);
    }

    #[cfg(test)]
    pub(crate) fn seal_own(
        &mut self,
        own_leaf: u32,
        text: &str,
        now: Instant,
    ) -> Result<ControlMessage, ChatError> {
        self.seal_own_with(own_leaf, text, None, now)
    }

    pub(crate) fn seal_own_with(
        &mut self,
        own_leaf: u32,
        text: &str,
        image: Option<ChatImage>,
        now: Instant,
    ) -> Result<ControlMessage, ChatError> {
        if text.is_empty() && image.is_none() {
            return Err(ChatError::Empty);
        }
        self.can_send(now)?;
        let entry = ChatEntry {
            guest: 0,
            leaf: own_leaf,
            name: String::new(),
            text: text.to_owned(),
            at_unix_ms: 0,
            image,
        };
        let plaintext =
            codec::encode_body(&entry).map_err(|err| ChatError::Failed(err.to_string()))?;
        let message = self
            .seal(ChatKind::Message, own_leaf, &plaintext)
            .map_err(ChatError::Failed)?;
        self.own_rate.record(now, false);
        Ok(message)
    }

    fn line(&self, entry: ChatEntry, host_name: &str) -> ChatLine {
        let own = entry.guest != 0 && self.own_guests.contains(&entry.guest);
        let name = if entry.guest == 0 && entry.name.is_empty() {
            host_name.to_owned()
        } else {
            entry.name
        };
        ChatLine {
            author: ChatAuthor {
                guest: entry.guest,
                leaf: entry.leaf,
                name,
            },
            text: entry.text,
            at_unix_ms: entry.at_unix_ms,
            own,
            image: entry.image.as_ref().map(picture_of),
        }
    }

    pub(crate) fn open_from_host(
        &mut self,
        kind: ChatKind,
        sealed: &SealedChat,
        host_leaf: u32,
        host_name: &str,
        now: Instant,
    ) -> Result<Option<Opened>, String> {
        if sealed.sender_leaf != host_leaf {
            return Err(format!(
                "it was sealed by leaf {}, which is not the host",
                sealed.sender_leaf
            ));
        }
        if sealed.ciphertext.len() > sealed_max(kind) {
            return Err("it is too large".to_owned());
        }
        let plaintext = match self.ring.open(kind, &from_wire(sealed)) {
            Ok(plaintext) => plaintext,
            Err(ChatCryptoError::UnknownEpoch(epoch))
                if self.ring.epoch().is_none_or(|newest| epoch > newest) =>
            {
                if self.pending.len() >= CHAT_PENDING_MAX {
                    self.pending.pop_front();
                }
                self.pending.push_back((kind, sealed.clone()));
                return Ok(None);
            }
            Err(err) => return Err(err.to_string()),
        };
        let opened = match kind {
            ChatKind::Message => {
                let entry: ChatEntry = codec::decode(&plaintext).map_err(|err| err.to_string())?;
                if !entry.within_limits() {
                    return Err("out of limits".to_owned());
                }
                if let Some(image) = &entry.image
                    && !self.remember(image)
                {
                    return Err("its image has the identifier of another one".to_owned());
                }
                let line = self.line(entry, host_name);
                if line.own {
                    self.own_rate.confirm(now);
                    if let Some(image) = &line.image {
                        self.own_images.settle(now, &image.id.0);
                    }
                }
                Opened::Message(line)
            }
            ChatKind::History => {
                let mut entries: Vec<ChatEntry> =
                    codec::decode(&plaintext).map_err(|err| err.to_string())?;
                if !ChatEntry::history_within_limits(&entries) {
                    return Err("history out of limits".to_owned());
                }
                self.forget_images();
                entries.retain(|entry| {
                    entry
                        .image
                        .as_ref()
                        .is_none_or(|image| self.remember(image))
                });
                let lines: Vec<ChatLine> = entries
                    .into_iter()
                    .map(|entry| self.line(entry, host_name))
                    .collect();
                for line in lines.iter().filter(|line| line.own) {
                    if let Some(image) = &line.image {
                        self.own_images.settle(now, &image.id.0);
                    }
                }
                Opened::History(lines)
            }
            ChatKind::Clear => {
                self.forget_images();
                Opened::Clear
            }
        };
        Ok(Some(opened))
    }

    pub(crate) fn flush_pending(
        &mut self,
        host_leaf: u32,
        host_name: &str,
        now: Instant,
    ) -> Vec<Result<Opened, String>> {
        std::mem::take(&mut self.pending)
            .into_iter()
            .filter_map(|(kind, sealed)| {
                self.open_from_host(kind, &sealed, host_leaf, host_name, now)
                    .transpose()
            })
            .collect()
    }
}
