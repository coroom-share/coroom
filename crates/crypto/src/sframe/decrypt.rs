use std::fmt;
use std::sync::Arc;

use ::sframe::crypto::DecryptionBufferView;
use ::sframe::frame::validation::{
    FrameValidation, ReplayAttackProtectionStore, Tolerance, UnvalidatedFrame,
};
use ::sframe::header::SframeHeader;

use super::ring::{EpochKeys, SenderKeys};
use super::{
    DecryptedFrame, FrameInfo, MAX_HEADER_LENGTH, MAX_LEAF_INDEX, MediaError, MediaKeyRing,
    REPLAY_WINDOW, TAG_LENGTH, TRACK_LENGTH,
};

struct Installed(Vec<Arc<EpochKeys>>);

impl Installed {
    fn find(&self, kid: u64) -> Option<(u64, &SenderKeys)> {
        let leaf = u32::try_from(kid & u64::from(MAX_LEAF_INDEX)).ok()?;
        self.0.iter().rev().find_map(|keys| {
            let sender = keys.sender(leaf)?;
            (sender.key_id == kid).then_some((keys.epoch, sender))
        })
    }
}

pub struct FrameDecryptor {
    ring: MediaKeyRing,
    generation: u64,
    installed: Installed,
    replay: ReplayAttackProtectionStore,
    aad: [u8; MAX_HEADER_LENGTH + TRACK_LENGTH],
}

impl FrameDecryptor {
    pub(super) fn new(ring: MediaKeyRing) -> Self {
        Self {
            ring,
            generation: u64::MAX,
            installed: Installed(Vec::new()),
            replay: ReplayAttackProtectionStore::new(Tolerance::new(REPLAY_WINDOW)),
            aad: [0u8; MAX_HEADER_LENGTH + TRACK_LENGTH],
        }
    }

    fn refresh(&mut self) {
        let generation = self.ring.generation();
        if generation == self.generation {
            return;
        }
        let (generation, epochs) = self.ring.snapshot();
        self.generation = generation;
        self.installed = Installed(epochs);
        let installed = &self.installed;
        self.replay.retain(|kid| {
            installed
                .0
                .iter()
                .any(|keys| keys.senders.iter().any(|s| s.key_id == kid))
        });
    }

    pub fn decrypt_into<'o>(
        &mut self,
        data: &[u8],
        out: &'o mut Vec<u8>,
    ) -> Result<(FrameInfo, &'o [u8]), MediaError> {
        self.refresh();
        let header = SframeHeader::deserialize(data).map_err(|_| MediaError::Malformed)?;
        let header_len = header.len();
        let aad_len = header_len + TRACK_LENGTH;
        if data.len() < aad_len + TAG_LENGTH {
            return Err(MediaError::Malformed);
        }
        let track = data[header_len];
        let kid = header.key_id();
        let counter = header.counter();
        let (epoch, sender) = self
            .installed
            .find(kid)
            .ok_or(MediaError::UnknownKey(kid))?;
        let token = self
            .replay
            .screen(UnvalidatedFrame::new(&header, &data[header_len..aad_len]))
            .map_err(|_| MediaError::Replay {
                key_id: kid,
                counter,
            })?;

        self.aad[..aad_len].copy_from_slice(&data[..aad_len]);
        out.clear();
        out.extend_from_slice(&data[aad_len..]);
        sender
            .decryption
            .decrypt(
                DecryptionBufferView {
                    aad: &mut self.aad[..aad_len],
                    data: &mut out[..],
                },
                counter,
            )
            .map_err(|_| MediaError::Authentication)?;
        out.truncate(out.len() - TAG_LENGTH);
        let info = FrameInfo {
            sender_leaf: sender.leaf_index,
            epoch,
            track,
            counter,
        };
        self.replay.record(token);
        Ok((info, &out[..]))
    }

    pub fn decrypt(&mut self, data: &[u8]) -> Result<DecryptedFrame, MediaError> {
        let mut payload = Vec::with_capacity(data.len());
        let (info, _) = self.decrypt_into(data, &mut payload)?;
        Ok(DecryptedFrame {
            sender_leaf: info.sender_leaf,
            epoch: info.epoch,
            track: info.track,
            payload,
        })
    }
}

impl fmt::Debug for FrameDecryptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FrameDecryptor").finish_non_exhaustive()
    }
}
