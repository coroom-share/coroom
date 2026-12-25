mod guest;
mod host;
mod own;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use coroom_transport::crypto::chat::{ChatKey, ChatKind, ChatRing};
use coroom_transport::proto::control::{ChatEntry, ChatImage, ControlMessage, SealedChat};

use super::image::{ImageId, ImageRate};
use super::rate::RateLimiter;
use super::wire::{to_wire, wrap};

#[derive(Debug, Default)]
pub(crate) struct ChatState {
    ring: ChatRing,
    history: VecDeque<ChatEntry>,
    pub(super) own_rate: RateLimiter,
    guest_rates: BTreeMap<u32, RateLimiter>,
    pub(super) pending: VecDeque<(ChatKind, SealedChat)>,
    own_guests: BTreeSet<u32>,
    pub(super) own_images: ImageRate,
    member_images: BTreeMap<[u8; 32], ImageRate>,
    seen_images: BTreeMap<ImageId, ChatImage>,
    seen_order: VecDeque<ImageId>,
}

const SEEN_IMAGES_MAX: usize = 256;

impl ChatState {
    pub(crate) fn install(&mut self, key: ChatKey, forget_older: bool) -> Result<(), String> {
        self.ring
            .install(key, forget_older)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn epoch(&self) -> Option<u64> {
        self.ring.epoch()
    }

    pub(crate) fn newest_key(&self) -> Option<ChatKey> {
        self.ring.newest().cloned()
    }

    pub(crate) fn image(&self, id: &ImageId) -> Option<ChatImage> {
        self.seen_images.get(id).cloned().or_else(|| {
            self.history
                .iter()
                .filter_map(|entry| entry.image.as_ref())
                .find(|image| image.id == *id)
                .cloned()
        })
    }

    fn remember(&mut self, image: &ChatImage) -> bool {
        if let Some(known) = self.seen_images.get(&image.id) {
            return known == image;
        }
        self.seen_images.insert(image.id, image.clone());
        self.seen_order.push_back(image.id);
        while self.seen_order.len() > SEEN_IMAGES_MAX {
            if let Some(oldest) = self.seen_order.pop_front() {
                self.seen_images.remove(&oldest);
            }
        }
        true
    }

    fn forget_images(&mut self) {
        self.seen_images.clear();
        self.seen_order.clear();
    }

    fn seal(
        &mut self,
        kind: ChatKind,
        own_leaf: u32,
        plaintext: &[u8],
    ) -> Result<ControlMessage, String> {
        self.ring
            .seal(kind, own_leaf, plaintext)
            .map(|sealed| wrap(kind, to_wire(sealed)))
            .map_err(|err| err.to_string())
    }
}
