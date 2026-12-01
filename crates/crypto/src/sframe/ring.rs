use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use super::backend::{DecryptionKey, EncryptionKey};
use super::error::crypto_error;
use super::{
    CIPHER_SUITE, FrameDecryptor, FrameEncryptor, MAX_LEAF_INDEX, MediaError, MediaKey,
    RETAINED_EPOCHS, key_id,
};

pub(super) struct SenderKeys {
    pub(super) leaf_index: u32,
    pub(super) key_id: u64,
    pub(super) encryption: EncryptionKey,
    pub(super) decryption: DecryptionKey,
    pub(super) next_counter: AtomicU64,
}

pub(super) struct EpochKeys {
    pub(super) epoch: u64,
    pub(super) senders: Vec<SenderKeys>,
}

impl EpochKeys {
    pub(super) fn sender(&self, leaf_index: u32) -> Option<&SenderKeys> {
        self.senders.iter().find(|s| s.leaf_index == leaf_index)
    }
}

struct Shared {
    generation: AtomicU64,
    epochs: Mutex<VecDeque<Arc<EpochKeys>>>,
}

#[derive(Clone)]
pub struct MediaKeyRing {
    shared: Arc<Shared>,
}

impl MediaKeyRing {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Shared {
                generation: AtomicU64::new(0),
                epochs: Mutex::new(VecDeque::with_capacity(RETAINED_EPOCHS + 1)),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Arc<EpochKeys>>> {
        self.shared
            .epochs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn install_epoch(&self, epoch: u64, members: &[(u32, MediaKey)]) -> Result<(), MediaError> {
        let senders = members
            .iter()
            .map(|(leaf_index, base_key)| {
                let leaf_index = *leaf_index;
                if leaf_index > MAX_LEAF_INDEX {
                    return Err(MediaError::LeafOutOfRange(leaf_index));
                }
                let kid = key_id(epoch, leaf_index);
                Ok(SenderKeys {
                    leaf_index,
                    key_id: kid,
                    encryption: EncryptionKey::derive_from(CIPHER_SUITE, kid, base_key.as_slice())
                        .map_err(crypto_error)?,
                    decryption: DecryptionKey::derive_from(CIPHER_SUITE, kid, base_key.as_slice())
                        .map_err(crypto_error)?,
                    next_counter: AtomicU64::new(0),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut epochs = self.lock();
        if let Some(newest) = epochs.back() {
            if epoch <= newest.epoch {
                return Err(MediaError::EpochNotNewer {
                    epoch,
                    newest: newest.epoch,
                });
            }
            if epoch & 0xFFFF == newest.epoch & 0xFFFF {
                return Err(MediaError::EpochCollision(epoch));
            }
        }
        epochs.push_back(Arc::new(EpochKeys { epoch, senders }));
        while epochs.len() > RETAINED_EPOCHS {
            epochs.pop_front();
        }
        self.shared.generation.fetch_add(1, Ordering::Release);
        Ok(())
    }

    pub fn epochs(&self) -> Vec<u64> {
        self.lock().iter().map(|keys| keys.epoch).collect()
    }

    pub fn encryptor(&self, own_leaf: u32) -> FrameEncryptor {
        FrameEncryptor::new(self.clone(), own_leaf)
    }

    pub fn decryptor(&self) -> FrameDecryptor {
        FrameDecryptor::new(self.clone())
    }

    pub(super) fn generation(&self) -> u64 {
        self.shared.generation.load(Ordering::Acquire)
    }

    pub(super) fn snapshot(&self) -> (u64, Vec<Arc<EpochKeys>>) {
        let epochs = self.lock();
        (self.generation(), epochs.iter().cloned().collect())
    }
}

impl Default for MediaKeyRing {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for MediaKeyRing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaKeyRing")
            .field("epochs", &self.epochs())
            .finish_non_exhaustive()
    }
}
