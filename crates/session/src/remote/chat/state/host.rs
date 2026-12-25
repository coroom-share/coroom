use std::collections::BTreeSet;
use std::time::Instant;

use coroom_transport::crypto::chat::{ChatCryptoError, ChatKind};
use coroom_transport::proto::codec;
use coroom_transport::proto::control::{
    CHAT_HISTORY_MAX, CHAT_MESSAGE_SEALED_MAX, ChatEntry, ControlMessage, SealedChat,
};

use super::super::image::ImageId;
use super::super::wire::from_wire;
use super::super::{
    CHAT_RATE_MESSAGES, CHAT_RATE_WINDOW, ChatError, unix_ms_now, validate_caption, validate_text,
};
use super::ChatState;
use crate::remote::host::truncate_name;

impl ChatState {
    pub(crate) fn own_rate(&mut self, now: Instant, confirmed: bool) -> Result<(), ChatError> {
        self.own_rate
            .try_record(now, confirmed)
            .map_err(ChatError::too_fast)
    }

    #[cfg(test)]
    pub(crate) fn accept_from_guest(
        &mut self,
        guest: u32,
        leaf: u32,
        name: &str,
        sealed: &SealedChat,
        now: Instant,
    ) -> Result<ChatEntry, String> {
        let entry = self.open_from_guest(guest, leaf, name, sealed)?;
        self.count_from_guest(guest, [guest as u8; 32], &entry, now)?;
        Ok(entry)
    }

    pub(crate) fn open_from_guest(
        &mut self,
        guest: u32,
        leaf: u32,
        name: &str,
        sealed: &SealedChat,
    ) -> Result<ChatEntry, String> {
        if sealed.sender_leaf != leaf {
            return Err(format!(
                "it was sealed by leaf {} and theirs is {leaf}",
                sealed.sender_leaf
            ));
        }
        if sealed.ciphertext.len() > CHAT_MESSAGE_SEALED_MAX {
            return Err("it is too large".to_owned());
        }
        let plaintext = match self.ring.open(ChatKind::Message, &from_wire(sealed)) {
            Ok(plaintext) => plaintext,
            Err(ChatCryptoError::UnknownEpoch(epoch)) => {
                return Err(format!(
                    "it arrived encrypted with keys of epoch {epoch}, which the room no longer \
                     uses (it was written just as someone was leaving)"
                ));
            }
            Err(err) => return Err(err.to_string()),
        };
        let entry: ChatEntry =
            codec::decode(&plaintext).map_err(|err| format!("it is not a chat message ({err})"))?;
        let text = match &entry.image {
            None => validate_text(&entry.text),
            Some(_) => validate_caption(&entry.text),
        }
        .map_err(|err| format!("it is not valid: {err}"))?;
        if entry
            .image
            .as_ref()
            .is_some_and(|image| !image.within_limits())
        {
            return Err("its image is out of limits".to_owned());
        }
        Ok(ChatEntry {
            guest,
            leaf,
            name: truncate_name(name),
            text,
            at_unix_ms: 0,
            image: entry.image,
        })
    }

    pub(crate) fn count_from_guest(
        &mut self,
        guest: u32,
        member: [u8; 32],
        entry: &ChatEntry,
        now: Instant,
    ) -> Result<(), String> {
        self.guest_rates
            .entry(guest)
            .or_default()
            .try_record(now, true)
            .map_err(|_| {
                format!(
                    "the sender is going too fast (more than {CHAT_RATE_MESSAGES} messages in {} s)",
                    CHAT_RATE_WINDOW.as_secs()
                )
            })?;
        let Some(image) = &entry.image else {
            return Ok(());
        };
        self.member_images.retain(|_, rate| !rate.is_idle(now));
        self.member_images
            .entry(member)
            .or_default()
            .try_record(now, image.sealed_len as usize)
            .map_err(|_| "the sender is sending too many images".to_owned())
    }

    pub(crate) fn post(
        &mut self,
        mut entry: ChatEntry,
        own_leaf: u32,
    ) -> Result<(ControlMessage, ChatEntry), String> {
        let last = self.history.back().map_or(0, |last| last.at_unix_ms);
        entry.at_unix_ms = unix_ms_now().max(last);
        let plaintext = codec::encode_body(&entry).map_err(|err| err.to_string())?;
        let message = self.seal(ChatKind::Message, own_leaf, &plaintext)?;
        self.history.push_back(entry.clone());
        while self.history.len() > CHAT_HISTORY_MAX {
            self.history.pop_front();
        }
        Ok((message, entry))
    }

    pub(crate) fn history_message(&mut self, own_leaf: u32) -> Result<ControlMessage, String> {
        let history: Vec<&ChatEntry> = self.history.iter().collect();
        let plaintext = codec::encode_body(&history).map_err(|err| err.to_string())?;
        self.seal(ChatKind::History, own_leaf, &plaintext)
    }

    pub(crate) fn clear(&mut self, own_leaf: u32) -> Result<ControlMessage, String> {
        let message = self.seal(ChatKind::Clear, own_leaf, &[])?;
        self.history.clear();
        Ok(message)
    }

    pub(crate) fn forget_guest(&mut self, guest: u32) {
        self.guest_rates.remove(&guest);
    }

    pub(crate) fn image_ids(&self) -> BTreeSet<ImageId> {
        self.history
            .iter()
            .filter_map(|entry| entry.image.as_ref().map(|image| image.id))
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn history(&self) -> Vec<ChatEntry> {
        self.history.iter().cloned().collect()
    }
}
