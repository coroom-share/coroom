mod keys;
mod sign;

use crate::identity::{PUBLIC_KEY_LENGTH, SIGNATURE_LENGTH};

pub use keys::{HybridPublicKey, HybridSignature, PqSigningKey};
pub use sign::verify_hybrid;

pub const ML_DSA_PUBLIC_KEY_LENGTH: usize = 1952;

pub const ML_DSA_SIGNATURE_LENGTH: usize = 3309;

pub const HYBRID_SIGNATURE_LENGTH: usize = SIGNATURE_LENGTH + ML_DSA_SIGNATURE_LENGTH;

pub const HYBRID_PUBLIC_KEY_LENGTH: usize =
    PUBLIC_KEY_LENGTH + ML_DSA_PUBLIC_KEY_LENGTH + SIGNATURE_LENGTH;

pub(crate) const ML_DSA_SEED_SALT: &[u8] = b"coroom ml-dsa-65 v1";

pub(crate) const HYBRID_SIGNATURE_PREFIX: &[u8] = b"\x01coroom hybrid signature v1\x00";

pub(crate) const ML_DSA_CONTEXT: &[u8] = b"coroom identity v1";

pub(crate) const ML_DSA_KEY_BINDING_PREFIX: &[u8] = b"\x02coroom ml-dsa key v1\x00";

pub(crate) fn hybrid_message(message: &[u8]) -> Vec<u8> {
    [HYBRID_SIGNATURE_PREFIX, message].concat()
}
