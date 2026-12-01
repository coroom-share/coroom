use std::collections::{BTreeMap, VecDeque};
use std::fmt;

use zeroize::Zeroizing;

use super::{CHAT_EPOCHS_KEPT, ChatCryptoError, ChatKey, ChatKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    pub epoch: u64,
    pub sender_leaf: u32,
    pub counter: u64,
    pub ciphertext: Vec<u8>,
}

#[derive(Default)]
pub struct ChatRing {
    keys: VecDeque<ChatKey>,
    next_counter: u64,
    seen: BTreeMap<(u64, u32), u64>,
}

impl fmt::Debug for ChatRing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChatRing")
            .field("epochs", &self.epochs())
            .finish_non_exhaustive()
    }
}

impl ChatRing {
    pub fn new() -> ChatRing {
        ChatRing::default()
    }

    pub fn install(&mut self, key: ChatKey, forget_older: bool) -> Result<(), ChatCryptoError> {
        if let Some(newest) = self.epoch()
            && key.epoch() <= newest
        {
            return Err(ChatCryptoError::StaleEpoch {
                epoch: key.epoch(),
                newest,
            });
        }
        if forget_older {
            self.keys.clear();
        }
        self.keys.push_back(key);
        while self.keys.len() > CHAT_EPOCHS_KEPT {
            self.keys.pop_front();
        }
        self.next_counter = 0;
        let oldest = self.keys.front().map_or(0, ChatKey::epoch);
        self.seen.retain(|(epoch, _), _| *epoch >= oldest);
        Ok(())
    }

    pub fn epoch(&self) -> Option<u64> {
        self.keys.back().map(ChatKey::epoch)
    }

    pub fn epochs(&self) -> Vec<u64> {
        self.keys.iter().map(ChatKey::epoch).collect()
    }

    pub fn newest(&self) -> Option<&ChatKey> {
        self.keys.back()
    }

    fn key(&self, epoch: u64) -> Option<&ChatKey> {
        self.keys.iter().find(|key| key.epoch() == epoch)
    }

    pub fn seal(
        &mut self,
        kind: ChatKind,
        own_leaf: u32,
        plaintext: &[u8],
    ) -> Result<Sealed, ChatCryptoError> {
        let key = self.keys.back().ok_or(ChatCryptoError::NoKey)?;
        let counter = self.next_counter;
        let next = counter.checked_add(1).ok_or(ChatCryptoError::Exhausted)?;
        let ciphertext = key.seal(kind, own_leaf, counter, plaintext)?;
        self.next_counter = next;
        Ok(Sealed {
            epoch: key.epoch(),
            sender_leaf: own_leaf,
            counter,
            ciphertext,
        })
    }

    pub fn open(
        &mut self,
        kind: ChatKind,
        sealed: &Sealed,
    ) -> Result<Zeroizing<Vec<u8>>, ChatCryptoError> {
        let key = self
            .key(sealed.epoch)
            .ok_or(ChatCryptoError::UnknownEpoch(sealed.epoch))?;
        let slot = (sealed.epoch, sealed.sender_leaf);
        if self
            .seen
            .get(&slot)
            .is_some_and(|last| sealed.counter <= *last)
        {
            return Err(ChatCryptoError::Replayed {
                epoch: sealed.epoch,
                leaf: sealed.sender_leaf,
                counter: sealed.counter,
            });
        }
        let plaintext = key.open(kind, sealed.sender_leaf, sealed.counter, &sealed.ciphertext)?;
        self.seen.insert(slot, sealed.counter);
        Ok(plaintext)
    }
}
