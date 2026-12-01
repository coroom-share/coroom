use std::fmt;

use ml_dsa::signature::Keypair;
use ml_dsa::{EncodedVerifyingKey, MlDsa65, SigningKey, VerifyingKey};

use super::{
    HYBRID_PUBLIC_KEY_LENGTH, HYBRID_SIGNATURE_LENGTH, ML_DSA_CONTEXT, ML_DSA_KEY_BINDING_PREFIX,
    ML_DSA_PUBLIC_KEY_LENGTH, ML_DSA_SIGNATURE_LENGTH,
};
use crate::identity::{
    IdentityError, PUBLIC_KEY_LENGTH, SIGNATURE_LENGTH, sha256_fingerprint, verify_signature,
};

pub struct PqSigningKey(pub(super) SigningKey<MlDsa65>);

impl PqSigningKey {
    pub fn public_key(&self) -> Box<[u8; ML_DSA_PUBLIC_KEY_LENGTH]> {
        boxed(self.0.verifying_key().encode().as_slice())
    }

    pub(super) fn sign(
        &self,
        message: &[u8],
    ) -> Result<Box<[u8; ML_DSA_SIGNATURE_LENGTH]>, IdentityError> {
        let signature = self
            .0
            .expanded_key()
            .sign_deterministic(message, ML_DSA_CONTEXT)
            .map_err(|_| IdentityError::Pkcs8("ML-DSA context too long".to_owned()))?;
        Ok(boxed(signature.encode().as_slice()))
    }
}

impl fmt::Debug for PqSigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PqSigningKey").finish_non_exhaustive()
    }
}

fn boxed<const N: usize>(bytes: &[u8]) -> Box<[u8; N]> {
    let mut out = Box::new([0u8; N]);
    out.copy_from_slice(bytes);
    out
}

#[derive(Clone, PartialEq, Eq)]
pub struct HybridPublicKey {
    pub ed25519: [u8; PUBLIC_KEY_LENGTH],
    pub ml_dsa: Box<[u8; ML_DSA_PUBLIC_KEY_LENGTH]>,
    pub binding: [u8; SIGNATURE_LENGTH],
}

impl HybridPublicKey {
    pub fn to_bytes(&self) -> Vec<u8> {
        [&self.ed25519[..], self.ml_dsa.as_slice(), &self.binding[..]].concat()
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<HybridPublicKey, IdentityError> {
        if bytes.len() != HYBRID_PUBLIC_KEY_LENGTH {
            return Err(IdentityError::InvalidPublicKey);
        }
        let (ed25519, rest) = bytes.split_at(PUBLIC_KEY_LENGTH);
        let (ml_dsa, binding) = rest.split_at(ML_DSA_PUBLIC_KEY_LENGTH);
        let ed25519: [u8; PUBLIC_KEY_LENGTH] = ed25519
            .try_into()
            .map_err(|_| IdentityError::InvalidPublicKey)?;
        let binding: [u8; SIGNATURE_LENGTH] = binding
            .try_into()
            .map_err(|_| IdentityError::InvalidPublicKey)?;
        verify_signature(&ed25519, &binding_message(&ed25519, ml_dsa), &binding)?;
        verifying_key(ml_dsa)?;
        Ok(HybridPublicKey {
            ed25519,
            ml_dsa: boxed(ml_dsa),
            binding,
        })
    }

    pub fn fingerprint(&self) -> String {
        sha256_fingerprint(&[&self.ed25519[..], self.ml_dsa.as_slice()].concat())
    }
}

impl fmt::Debug for HybridPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HybridPublicKey")
            .field("ed25519", &sha256_fingerprint(&self.ed25519))
            .field("fingerprint", &self.fingerprint())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct HybridSignature {
    pub ed25519: [u8; SIGNATURE_LENGTH],
    pub ml_dsa: Box<[u8; ML_DSA_SIGNATURE_LENGTH]>,
}

impl HybridSignature {
    pub fn to_bytes(&self) -> Vec<u8> {
        [&self.ed25519[..], self.ml_dsa.as_slice()].concat()
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<HybridSignature, IdentityError> {
        if bytes.len() != HYBRID_SIGNATURE_LENGTH {
            return Err(IdentityError::InvalidPublicKey);
        }
        let (ed25519, ml_dsa) = bytes.split_at(SIGNATURE_LENGTH);
        let ed25519: [u8; SIGNATURE_LENGTH] = ed25519
            .try_into()
            .map_err(|_| IdentityError::InvalidPublicKey)?;
        Ok(HybridSignature {
            ed25519,
            ml_dsa: boxed(ml_dsa),
        })
    }
}

impl fmt::Debug for HybridSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HybridSignature").finish_non_exhaustive()
    }
}

pub(super) fn binding_message(ed25519: &[u8; PUBLIC_KEY_LENGTH], ml_dsa: &[u8]) -> Vec<u8> {
    [ML_DSA_KEY_BINDING_PREFIX, &ed25519[..], ml_dsa].concat()
}

pub(super) fn verifying_key(bytes: &[u8]) -> Result<VerifyingKey<MlDsa65>, IdentityError> {
    let encoded = EncodedVerifyingKey::<MlDsa65>::try_from(bytes)
        .map_err(|_| IdentityError::InvalidPublicKey)?;
    Ok(VerifyingKey::decode(&encoded))
}
