use std::fmt;

use ::hpke::Kem as _;

use super::HpkeError;
#[cfg(feature = "pq")]
use super::XWING_PUBLIC_KEY_LENGTH;
use super::keys::X25519Kem;
#[cfg(feature = "pq")]
use super::keys::{XWingKem, pq_key_message, public_key};
use crate::identity::{PUBLIC_KEY_LENGTH, sha256_fingerprint};
#[cfg(feature = "pq")]
use crate::identity::{SIGNATURE_LENGTH, verify_signature};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kem {
    X25519,
    #[cfg(feature = "pq")]
    XWing,
}

impl Kem {
    pub fn id(self) -> u16 {
        match self {
            Kem::X25519 => X25519Kem::KEM_ID,
            #[cfg(feature = "pq")]
            Kem::XWing => XWingKem::KEM_ID,
        }
    }

    pub fn from_id(id: u16) -> Result<Kem, HpkeError> {
        if id == X25519Kem::KEM_ID {
            return Ok(Kem::X25519);
        }
        #[cfg(feature = "pq")]
        if id == XWingKem::KEM_ID {
            return Ok(Kem::XWing);
        }
        Err(HpkeError::UnsupportedKem(id))
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum RecipientKey {
    Identity([u8; PUBLIC_KEY_LENGTH]),
    #[cfg(feature = "pq")]
    XWing {
        identity: [u8; PUBLIC_KEY_LENGTH],
        key: Box<[u8; XWING_PUBLIC_KEY_LENGTH]>,
    },
}

impl RecipientKey {
    pub fn identity(public_key: [u8; PUBLIC_KEY_LENGTH]) -> RecipientKey {
        RecipientKey::Identity(public_key)
    }

    #[cfg(feature = "pq")]
    pub fn from_signed_pq_key(
        identity: [u8; PUBLIC_KEY_LENGTH],
        signed: &[u8],
    ) -> Result<RecipientKey, HpkeError> {
        if signed.len() != XWING_PUBLIC_KEY_LENGTH + SIGNATURE_LENGTH {
            return Err(HpkeError::Malformed);
        }
        let (key, signature) = signed.split_at(XWING_PUBLIC_KEY_LENGTH);
        let signature: [u8; SIGNATURE_LENGTH] =
            signature.try_into().map_err(|_| HpkeError::Malformed)?;
        verify_signature(&identity, &pq_key_message(&identity, key), &signature)
            .map_err(|_| HpkeError::BadKeySignature)?;
        public_key::<XWingKem>(key)?;
        let key: [u8; XWING_PUBLIC_KEY_LENGTH] =
            key.try_into().map_err(|_| HpkeError::Malformed)?;
        Ok(RecipientKey::XWing {
            identity,
            key: Box::new(key),
        })
    }

    pub fn identity_key(&self) -> &[u8; PUBLIC_KEY_LENGTH] {
        match self {
            RecipientKey::Identity(identity) => identity,
            #[cfg(feature = "pq")]
            RecipientKey::XWing { identity, .. } => identity,
        }
    }

    pub fn kem(&self) -> Kem {
        match self {
            RecipientKey::Identity(_) => Kem::X25519,
            #[cfg(feature = "pq")]
            RecipientKey::XWing { .. } => Kem::XWing,
        }
    }
}

impl fmt::Debug for RecipientKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecipientKey")
            .field("kem", &self.kem())
            .field("identity", &sha256_fingerprint(self.identity_key()))
            .finish()
    }
}
