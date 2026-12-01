use std::fmt;

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use zeroize::Zeroizing;

use super::{CHAT_KEY_LENGTH, ChatCryptoError, ChatKind, TAG_LEN, chat_aad, chat_nonce};

#[derive(Clone)]
pub struct ChatKey {
    epoch: u64,
    pub(super) secret: Zeroizing<[u8; CHAT_KEY_LENGTH]>,
}

impl fmt::Debug for ChatKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChatKey")
            .field("epoch", &self.epoch)
            .finish_non_exhaustive()
    }
}

impl ChatKey {
    pub fn new(epoch: u64, secret: [u8; CHAT_KEY_LENGTH]) -> ChatKey {
        ChatKey {
            epoch,
            secret: Zeroizing::new(secret),
        }
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    fn aead(&self, error: ChatCryptoError) -> Result<LessSafeKey, ChatCryptoError> {
        UnboundKey::new(&AES_256_GCM, self.secret.as_ref())
            .map(LessSafeKey::new)
            .map_err(|_| error)
    }

    pub fn seal(
        &self,
        kind: ChatKind,
        sender_leaf: u32,
        counter: u64,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, ChatCryptoError> {
        let mut body = plaintext.to_vec();
        self.aead(ChatCryptoError::Seal)?
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(chat_nonce(sender_leaf, counter)),
                Aad::from(chat_aad(self.epoch, kind)),
                &mut body,
            )
            .map_err(|_| ChatCryptoError::Seal)?;
        Ok(body)
    }

    pub fn open(
        &self,
        kind: ChatKind,
        sender_leaf: u32,
        counter: u64,
        ciphertext: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, ChatCryptoError> {
        if ciphertext.len() < TAG_LEN {
            return Err(ChatCryptoError::Corrupt);
        }
        let mut body = Zeroizing::new(ciphertext.to_vec());
        let len = self
            .aead(ChatCryptoError::Corrupt)?
            .open_in_place(
                Nonce::assume_unique_for_key(chat_nonce(sender_leaf, counter)),
                Aad::from(chat_aad(self.epoch, kind)),
                body.as_mut_slice(),
            )
            .map_err(|_| ChatCryptoError::Corrupt)?
            .len();
        body.truncate(len);
        Ok(body)
    }
}
