use ::hpke::aead::AesGcm256;
use ::hpke::kdf::HkdfSha256;
use ::hpke::{Kem as KemTrait, OpModeR, OpModeS, Serializable as _};
use zeroize::Zeroizing;

use super::keys::{X25519Kem, encapped_key, public_key, x25519_private, x25519_public_key};
#[cfg(feature = "pq")]
use super::keys::{XWingKem, xwing_private};
use super::{
    HpkeError, Kem, RecipientKey, SEAL_LABEL, check_len, crypto_error, encode_kem_enc, labeled,
    split_kem_enc,
};
use crate::identity::Identity;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    pub kem: Kem,
    pub enc: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

impl Sealed {
    pub fn to_bytes(&self) -> Vec<u8> {
        encode_kem_enc(self.kem, &self.enc, &self.ciphertext)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Sealed, HpkeError> {
        let (kem, enc, rest) = split_kem_enc(bytes)?;
        Ok(Sealed {
            kem,
            enc: enc.to_vec(),
            ciphertext: rest.to_vec(),
        })
    }
}

fn seal_to<K: KemTrait>(
    pk: &[u8],
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), HpkeError> {
    let pk = public_key::<K>(pk)?;
    let (enc, ciphertext) = ::hpke::single_shot_seal::<AesGcm256, HkdfSha256, K>(
        &OpModeS::Base,
        &pk,
        info,
        plaintext,
        aad,
    )
    .map_err(crypto_error)?;
    Ok((enc.to_bytes().to_vec(), ciphertext))
}

pub fn seal(
    recipient: &RecipientKey,
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Sealed, HpkeError> {
    check_len(info)?;
    check_len(aad)?;
    let info = labeled(SEAL_LABEL, &[info]);
    let (enc, ciphertext) = match recipient {
        RecipientKey::Identity(identity) => {
            seal_to::<X25519Kem>(&x25519_public_key(identity)?, &info, aad, plaintext)?
        }
        #[cfg(feature = "pq")]
        RecipientKey::XWing { key, .. } => {
            seal_to::<XWingKem>(key.as_slice(), &info, aad, plaintext)?
        }
    };
    Ok(Sealed {
        kem: recipient.kem(),
        enc,
        ciphertext,
    })
}

fn open_with<K: KemTrait>(
    sk: &K::PrivateKey,
    info: &[u8],
    aad: &[u8],
    sealed: &Sealed,
) -> Result<Vec<u8>, HpkeError> {
    let enc = encapped_key::<K>(&sealed.enc)?;
    ::hpke::single_shot_open::<AesGcm256, HkdfSha256, K>(
        &OpModeR::Base,
        sk,
        &enc,
        info,
        &sealed.ciphertext,
        aad,
    )
    .map_err(|_| HpkeError::OpenFailed)
}

pub fn open(
    identity: &Identity,
    info: &[u8],
    aad: &[u8],
    sealed: &Sealed,
) -> Result<Zeroizing<Vec<u8>>, HpkeError> {
    check_len(info)?;
    check_len(aad)?;
    let info = labeled(SEAL_LABEL, &[info]);
    let plaintext = match sealed.kem {
        Kem::X25519 => open_with::<X25519Kem>(&x25519_private(identity)?, &info, aad, sealed),
        #[cfg(feature = "pq")]
        Kem::XWing => open_with::<XWingKem>(&xwing_private(identity)?, &info, aad, sealed),
    }?;
    Ok(Zeroizing::new(plaintext))
}
