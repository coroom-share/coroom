mod error;
mod image;
mod key;
mod ring;

use aws_lc_rs::aead::NONCE_LEN;

pub use error::ChatCryptoError;
pub use image::{
    IMAGE_ID_LENGTH, IMAGE_KEY_LENGTH, IMAGE_LABEL, SealedImage, image_aad, open_image, seal_image,
};
pub use key::ChatKey;
pub use ring::{ChatRing, Sealed};

pub const CHAT_EXPORTER_LABEL: &str = "coroom chat v1";

pub const CHAT_KEY_LENGTH: usize = 32;

pub const TAG_LEN: usize = 16;

pub const CHAT_EPOCHS_KEPT: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChatKind {
    Message = 1,
    History = 2,
    Clear = 3,
}

pub fn chat_key_context(epoch: u64) -> [u8; 8] {
    epoch.to_be_bytes()
}

pub fn chat_nonce(sender_leaf: u32, counter: u64) -> [u8; NONCE_LEN] {
    let mut nonce = [0u8; NONCE_LEN];
    nonce[..4].copy_from_slice(&sender_leaf.to_be_bytes());
    nonce[4..].copy_from_slice(&counter.to_be_bytes());
    nonce
}

pub fn chat_aad(epoch: u64, kind: ChatKind) -> [u8; 9] {
    let mut aad = [0u8; 9];
    aad[..8].copy_from_slice(&epoch.to_be_bytes());
    aad[8] = kind as u8;
    aad
}

#[cfg(test)]
mod tests;
