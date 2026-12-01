use zeroize::Zeroizing;

mod error;
mod kem;
mod keys;
mod pairwise;
mod sealing;

pub use error::HpkeError;
pub use kem::{Kem, RecipientKey};
#[cfg(all(test, feature = "pq"))]
pub(crate) use keys::pq_key_message;
#[cfg(feature = "pq")]
pub use keys::signed_pq_key;
pub use keys::x25519_public_key;
pub use pairwise::{PairwiseOffer, accept_pairwise_secret, derive_pairwise_secret};
#[cfg(all(test, feature = "pq"))]
pub(crate) use pairwise::{offer_message, pairwise_info};
pub use sealing::{Sealed, open, seal};

pub const MAX_INFO_LENGTH: usize = 4096;

pub const PAIRWISE_SECRET_LENGTH: usize = 32;

pub type PairwiseSecret = Zeroizing<[u8; PAIRWISE_SECRET_LENGTH]>;

#[cfg(feature = "pq")]
pub const XWING_PUBLIC_KEY_LENGTH: usize = 1216;

pub(crate) const SEAL_LABEL: &[u8] = b"coroom hpke v1\0";
pub(crate) const PAIRWISE_LABEL: &[u8] = b"coroom pairwise v1\0";
pub(crate) const PAIRWISE_EXPORT_CONTEXT: &[u8] = b"coroom pairwise secret";
#[cfg(feature = "pq")]
pub(crate) const XWING_SEED_SALT: &[u8] = b"coroom xwing v1";
#[cfg(feature = "pq")]
pub(crate) const XWING_KEY_SIGNATURE_LABEL: &[u8] = b"coroom xwing key v1\0";

fn crypto_error(err: ::hpke::HpkeError) -> HpkeError {
    HpkeError::Crypto(err.to_string())
}

fn labeled(label: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(label.len() + parts.iter().map(|p| p.len()).sum::<usize>());
    out.extend_from_slice(label);
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

fn check_len(data: &[u8]) -> Result<(), HpkeError> {
    if data.len() > MAX_INFO_LENGTH {
        Err(HpkeError::TooLong)
    } else {
        Ok(())
    }
}

fn encode_kem_enc(kem: Kem, enc: &[u8], tail: &[u8]) -> Vec<u8> {
    let enc_len = u16::try_from(enc.len()).unwrap_or(u16::MAX).to_be_bytes();
    labeled(&kem.id().to_be_bytes(), &[&enc_len, enc, tail])
}

fn split_kem_enc(bytes: &[u8]) -> Result<(Kem, &[u8], &[u8]), HpkeError> {
    let [k0, k1, l0, l1, rest @ ..] = bytes else {
        return Err(HpkeError::Malformed);
    };
    let kem = Kem::from_id(u16::from_be_bytes([*k0, *k1]))?;
    let enc_len = usize::from(u16::from_be_bytes([*l0, *l1]));
    if rest.len() < enc_len {
        return Err(HpkeError::Malformed);
    }
    let (enc, rest) = rest.split_at(enc_len);
    Ok((kem, enc, rest))
}

#[cfg(test)]
mod tests;
