use std::fmt;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use ::sframe::crypto::EncryptionBufferView;
use ::sframe::header::SframeHeader;

use super::backend::EncryptionKey;
use super::error::crypto_error;
use super::ring::EpochKeys;
use super::{MAX_OVERHEAD, MediaError, MediaKeyRing, TAG_LENGTH};

pub struct FrameEncryptor {
    ring: MediaKeyRing,
    own_leaf: Option<u32>,
    generation: u64,
    current: Option<(Arc<EpochKeys>, usize)>,
}

impl FrameEncryptor {
    pub(super) fn new(ring: MediaKeyRing) -> Self {
        Self {
            ring,
            own_leaf: None,
            generation: u64::MAX,
            current: None,
        }
    }

    fn refresh(&mut self) {
        let generation = self.ring.generation();
        if generation == self.generation {
            return;
        }
        let (generation, epochs) = self.ring.snapshot();
        self.generation = generation;
        self.own_leaf = self.ring.own_leaf();
        let Some(own_leaf) = self.own_leaf else {
            self.current = None;
            return;
        };
        self.current = epochs.into_iter().rev().find_map(|keys| {
            let index = keys.senders.iter().position(|s| s.leaf_index == own_leaf)?;
            Some((keys, index))
        });
    }

    pub fn epoch(&mut self) -> Option<u64> {
        self.refresh();
        self.current.as_ref().map(|(keys, _)| keys.epoch)
    }

    pub fn encrypt_into(
        &mut self,
        track: u8,
        frame: &[u8],
        out: &mut Vec<u8>,
    ) -> Result<u64, MediaError> {
        self.refresh();
        let Some((keys, index)) = self.current.as_ref() else {
            return Err(match self.own_leaf {
                Some(leaf) => MediaError::NoSendingKey(leaf),
                None => MediaError::NoOwnLeaf,
            });
        };
        let sender = &keys.senders[*index];
        let counter = sender.next_counter.fetch_add(1, Ordering::Relaxed);
        if counter == u64::MAX {
            return Err(MediaError::CounterExhausted);
        }
        seal(
            &sender.encryption,
            sender.key_id,
            counter,
            &[track],
            frame,
            out,
        )?;
        Ok(counter)
    }

    pub fn encrypt(&mut self, track: u8, frame: &[u8]) -> Result<Vec<u8>, MediaError> {
        let mut out = Vec::with_capacity(frame.len() + MAX_OVERHEAD);
        self.encrypt_into(track, frame, &mut out)?;
        Ok(out)
    }
}

impl fmt::Debug for FrameEncryptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FrameEncryptor")
            .field("own_leaf", &self.own_leaf)
            .finish_non_exhaustive()
    }
}

pub(super) fn seal(
    key: &EncryptionKey,
    kid: u64,
    counter: u64,
    metadata: &[u8],
    plaintext: &[u8],
    out: &mut Vec<u8>,
) -> Result<(), MediaError> {
    let header = SframeHeader::new(kid, counter);
    let aad_len = header.len() + metadata.len();
    out.clear();
    out.resize(aad_len, 0);
    header.serialize(&mut out[..]).map_err(crypto_error)?;
    out[header.len()..aad_len].copy_from_slice(metadata);
    out.extend_from_slice(plaintext);
    out.resize(aad_len + plaintext.len() + TAG_LENGTH, 0);
    let (aad, rest) = out.split_at_mut(aad_len);
    let (data, tag) = rest.split_at_mut(plaintext.len());
    key.encrypt(EncryptionBufferView { aad, data, tag }, counter)
        .map_err(crypto_error)
}
