use ::sframe::CipherSuite;
use ::sframe::crypto::{
    AeadDecrypt, AeadEncrypt, DecryptionBufferView, EncryptionBufferView, KeyDerivation,
    get_hkdf_key_expand_label, get_hkdf_salt_expand_label,
};
use ::sframe::error::{Result, SframeError};
use ::sframe::header::KeyId;
use ::sframe::key::{GenericDecryptionKey, GenericEncryptionKey};
use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use sha2::Sha512;
use zeroize::Zeroizing;

use super::CIPHER_SUITE;

pub(super) type EncryptionKey = GenericEncryptionKey<AwsLcAead, HkdfSha512>;
pub(super) type DecryptionKey = GenericDecryptionKey<AwsLcAead, HkdfSha512>;

pub(super) struct SframeSecret {
    key: LessSafeKey,
    salt: Zeroizing<[u8; NONCE_LEN]>,
}

impl SframeSecret {
    fn nonce(&self, counter: u64) -> Nonce {
        let mut nonce = *self.salt;
        for (byte, ctr) in nonce[NONCE_LEN - 8..].iter_mut().zip(counter.to_be_bytes()) {
            *byte ^= ctr;
        }
        Nonce::assume_unique_for_key(nonce)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AwsLcAead;

impl TryFrom<CipherSuite> for AwsLcAead {
    type Error = SframeError;

    fn try_from(cipher_suite: CipherSuite) -> Result<Self> {
        if cipher_suite == CIPHER_SUITE {
            Ok(AwsLcAead)
        } else {
            Err(SframeError::UnsupportedCipherSuite)
        }
    }
}

impl AeadEncrypt for AwsLcAead {
    type Secret = SframeSecret;

    fn encrypt<'a, B>(&self, secret: &SframeSecret, buffer: B, counter: u64) -> Result<()>
    where
        B: Into<EncryptionBufferView<'a>>,
    {
        let view = buffer.into();
        let tag = secret
            .key
            .seal_in_place_separate_tag(secret.nonce(counter), Aad::from(&*view.aad), view.data)
            .map_err(|_| SframeError::EncryptionFailure)?;
        if view.tag.len() != tag.as_ref().len() {
            return Err(SframeError::EncryptionFailure);
        }
        view.tag.copy_from_slice(tag.as_ref());
        Ok(())
    }
}

impl AeadDecrypt for AwsLcAead {
    type Secret = SframeSecret;

    fn decrypt<'a, B>(&self, secret: &SframeSecret, buffer: B, counter: u64) -> Result<()>
    where
        B: Into<DecryptionBufferView<'a>>,
    {
        let view = buffer.into();
        secret
            .key
            .open_in_place(secret.nonce(counter), Aad::from(&*view.aad), view.data)
            .map(|_| ())
            .map_err(|_| SframeError::DecryptionFailure)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct HkdfSha512;

impl KeyDerivation for HkdfSha512 {
    type Secret = SframeSecret;

    fn expand_from<M, K>(suite: CipherSuite, key_material: M, key_id: K) -> Result<SframeSecret>
    where
        M: AsRef<[u8]>,
        K: Into<KeyId>,
    {
        if suite != CIPHER_SUITE {
            return Err(SframeError::UnsupportedCipherSuite);
        }
        let key_id = key_id.into();
        let hkdf = hkdf::Hkdf::<Sha512>::new(None, key_material.as_ref());
        let mut key = Zeroizing::new([0u8; 32]);
        hkdf.expand(&get_hkdf_key_expand_label(key_id, suite), key.as_mut())
            .map_err(|_| SframeError::KeyDerivationFailure)?;
        let mut salt = Zeroizing::new([0u8; NONCE_LEN]);
        hkdf.expand(&get_hkdf_salt_expand_label(key_id, suite), salt.as_mut())
            .map_err(|_| SframeError::KeyDerivationFailure)?;
        let key = UnboundKey::new(&AES_256_GCM, key.as_slice())
            .map_err(|_| SframeError::KeyDerivationFailure)?;
        Ok(SframeSecret {
            key: LessSafeKey::new(key),
            salt,
        })
    }
}
