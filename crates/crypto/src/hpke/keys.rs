use ::hpke::kem::X25519HkdfSha256;
use ::hpke::{Deserializable, Kem as KemTrait};
use ed25519_dalek::VerifyingKey;
use zeroize::Zeroizing;

use super::{HpkeError, crypto_error};
#[cfg(feature = "pq")]
use super::{XWING_KEY_SIGNATURE_LABEL, XWING_PUBLIC_KEY_LENGTH, XWING_SEED_SALT, labeled};
#[cfg(feature = "pq")]
use crate::identity::SIGNATURE_LENGTH;
use crate::identity::{Identity, PUBLIC_KEY_LENGTH};

pub(super) type X25519Kem = X25519HkdfSha256;

#[cfg(feature = "pq")]
pub(super) type XWingKem = ::hpke::kem::XWing;

pub(super) fn public_key<K: KemTrait>(bytes: &[u8]) -> Result<K::PublicKey, HpkeError> {
    K::PublicKey::from_bytes(bytes).map_err(|_| HpkeError::InvalidPublicKey)
}

pub(super) fn encapped_key<K: KemTrait>(bytes: &[u8]) -> Result<K::EncappedKey, HpkeError> {
    K::EncappedKey::from_bytes(bytes).map_err(|_| HpkeError::Malformed)
}

pub(super) fn x25519_private(
    identity: &Identity,
) -> Result<<X25519Kem as KemTrait>::PrivateKey, HpkeError> {
    let scalar = Zeroizing::new(identity.signing_key().to_scalar_bytes());
    <X25519Kem as KemTrait>::PrivateKey::from_bytes(scalar.as_slice()).map_err(crypto_error)
}

pub fn x25519_public_key(identity: &[u8; PUBLIC_KEY_LENGTH]) -> Result<[u8; 32], HpkeError> {
    Ok(VerifyingKey::from_bytes(identity)
        .map_err(|_| HpkeError::InvalidPublicKey)?
        .to_montgomery()
        .to_bytes())
}

#[cfg(feature = "pq")]
pub(super) fn xwing_private(
    identity: &Identity,
) -> Result<<XWingKem as KemTrait>::PrivateKey, HpkeError> {
    let mut seed = Zeroizing::new([0u8; 32]);
    hkdf::Hkdf::<sha2::Sha256>::new(Some(XWING_SEED_SALT), identity.signing_key().as_bytes())
        .expand(&[], seed.as_mut())
        .map_err(|err| HpkeError::Crypto(err.to_string()))?;
    <XWingKem as KemTrait>::PrivateKey::from_bytes(seed.as_slice()).map_err(crypto_error)
}

#[cfg(feature = "pq")]
pub(crate) fn pq_key_message(identity: &[u8; PUBLIC_KEY_LENGTH], key: &[u8]) -> Vec<u8> {
    labeled(XWING_KEY_SIGNATURE_LABEL, &[identity, key])
}

#[cfg(feature = "pq")]
pub fn signed_pq_key(identity: &Identity) -> Result<Vec<u8>, HpkeError> {
    use ::hpke::Serializable as _;
    let public = XWingKem::sk_to_pk(&xwing_private(identity)?).to_bytes();
    let signature = identity.sign(&pq_key_message(&identity.public_key(), &public));
    let mut out = Vec::with_capacity(XWING_PUBLIC_KEY_LENGTH + SIGNATURE_LENGTH);
    out.extend_from_slice(&public);
    out.extend_from_slice(&signature);
    Ok(out)
}
