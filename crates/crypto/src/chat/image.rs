use std::fmt;

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use zeroize::Zeroizing;

use super::{ChatCryptoError, TAG_LEN};

pub const IMAGE_LABEL: &[u8] = b"coroom chat image v1";

pub const IMAGE_ID_LENGTH: usize = 16;

pub const IMAGE_KEY_LENGTH: usize = 32;

pub struct SealedImage {
    pub id: [u8; IMAGE_ID_LENGTH],
    pub key: Zeroizing<[u8; IMAGE_KEY_LENGTH]>,
    pub sealed: Vec<u8>,
}

impl fmt::Debug for SealedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SealedImage")
            .field("id", &self.id)
            .field("sealed_len", &self.sealed.len())
            .finish_non_exhaustive()
    }
}

pub fn image_aad(id: &[u8; IMAGE_ID_LENGTH]) -> Vec<u8> {
    [IMAGE_LABEL, id.as_slice()].concat()
}

fn aead(
    key: &[u8; IMAGE_KEY_LENGTH],
    error: ChatCryptoError,
) -> Result<LessSafeKey, ChatCryptoError> {
    UnboundKey::new(&AES_256_GCM, key)
        .map(LessSafeKey::new)
        .map_err(|_| error)
}

pub fn seal_image(plaintext: &[u8]) -> Result<SealedImage, ChatCryptoError> {
    let mut id = [0u8; IMAGE_ID_LENGTH];
    let mut key = Zeroizing::new([0u8; IMAGE_KEY_LENGTH]);
    getrandom::fill(&mut id).map_err(|_| ChatCryptoError::Seal)?;
    getrandom::fill(key.as_mut()).map_err(|_| ChatCryptoError::Seal)?;
    let mut sealed = Vec::with_capacity(plaintext.len() + TAG_LEN);
    sealed.extend_from_slice(plaintext);
    aead(&key, ChatCryptoError::Seal)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key([0; NONCE_LEN]),
            Aad::from(image_aad(&id)),
            &mut sealed,
        )
        .map_err(|_| ChatCryptoError::Seal)?;
    Ok(SealedImage { id, key, sealed })
}

pub fn open_image(
    key: &[u8; IMAGE_KEY_LENGTH],
    id: &[u8; IMAGE_ID_LENGTH],
    sealed: &[u8],
) -> Result<Vec<u8>, ChatCryptoError> {
    if sealed.len() < TAG_LEN {
        return Err(ChatCryptoError::Corrupt);
    }
    let mut body = sealed.to_vec();
    let len = aead(key, ChatCryptoError::Corrupt)?
        .open_in_place(
            Nonce::assume_unique_for_key([0; NONCE_LEN]),
            Aad::from(image_aad(id)),
            body.as_mut_slice(),
        )
        .map_err(|_| ChatCryptoError::Corrupt)?
        .len();
    body.truncate(len);
    Ok(body)
}
