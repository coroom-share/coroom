use ::sframe::CipherSuite;
use zeroize::Zeroizing;

mod backend;
mod decrypt;
mod encrypt;
mod error;
mod ring;

pub use decrypt::FrameDecryptor;
pub use encrypt::FrameEncryptor;
pub use error::MediaError;
pub use ring::MediaKeyRing;

pub const CIPHER_SUITE: CipherSuite = CipherSuite::AesGcm256Sha512;

pub const MEDIA_KEY_LENGTH: usize = 32;

pub type MediaKey = Zeroizing<[u8; MEDIA_KEY_LENGTH]>;

pub const MAX_LEAF_INDEX: u32 = 0xFFFF;

pub const REPLAY_WINDOW: usize = 128;

pub const TAG_LENGTH: usize = 16;

pub const TRACK_LENGTH: usize = 1;

pub const MAX_HEADER_LENGTH: usize = 1 + 8 + 8;

pub const MAX_OVERHEAD: usize = MAX_HEADER_LENGTH + TRACK_LENGTH + TAG_LENGTH;

pub const RETAINED_EPOCHS: usize = 2;

pub fn media_key_context(leaf_index: u32, epoch: u64) -> [u8; 12] {
    let mut context = [0u8; 12];
    context[..4].copy_from_slice(&leaf_index.to_be_bytes());
    context[4..].copy_from_slice(&epoch.to_be_bytes());
    context
}

pub fn key_id(epoch: u64, leaf_index: u32) -> u64 {
    ((epoch & 0xFFFF) << 16) | u64::from(leaf_index & MAX_LEAF_INDEX)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameInfo {
    pub sender_leaf: u32,
    pub epoch: u64,
    pub track: u8,
    pub counter: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecryptedFrame {
    pub sender_leaf: u32,
    pub epoch: u64,
    pub track: u8,
    pub payload: Vec<u8>,
}

#[cfg(test)]
mod tests;
