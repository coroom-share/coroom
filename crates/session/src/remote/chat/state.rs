mod guest;
mod host;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use coroom_transport::crypto::chat::{ChatKey, ChatKind, ChatRing};
use coroom_transport::proto::control::{ChatEntry, ControlMessage, SealedChat};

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
}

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
