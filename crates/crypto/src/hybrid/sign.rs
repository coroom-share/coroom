use ml_dsa::{EncodedSignature, MlDsa65, Signature, SigningKey};
use sha2::Sha256;
use zeroize::Zeroizing;

use super::keys::{binding_message, verifying_key};
use super::{
    HybridPublicKey, HybridSignature, ML_DSA_CONTEXT, ML_DSA_SEED_SALT, PqSigningKey,
    hybrid_message,
};
use crate::identity::{Identity, IdentityError, verify_signature};

impl Identity {
    pub fn pq_signing_key(&self) -> Result<PqSigningKey, IdentityError> {
        let mut seed = Zeroizing::new([0u8; 32]);
        hkdf::Hkdf::<Sha256>::new(Some(ML_DSA_SEED_SALT), self.signing_key().as_bytes())
            .expand(&[], seed.as_mut())
            .map_err(|_| IdentityError::Pkcs8("HKDF could not derive the ML-DSA seed".into()))?;
        let xi = ml_dsa::Seed::from(*seed);
        Ok(PqSigningKey(SigningKey::from_seed(&xi)))
    }

    pub fn hybrid_public_key(&self) -> Result<HybridPublicKey, IdentityError> {
        let ml_dsa = self.pq_signing_key()?.public_key();
        let ed25519 = self.public_key();
        let binding = self.sign(&binding_message(&ed25519, ml_dsa.as_slice()));
        Ok(HybridPublicKey {
            ed25519,
            ml_dsa,
            binding,
        })
    }

    pub fn sign_hybrid(&self, message: &[u8]) -> Result<HybridSignature, IdentityError> {
        let signed = hybrid_message(message);
        Ok(HybridSignature {
            ed25519: self.sign(&signed),
            ml_dsa: self.pq_signing_key()?.sign(&signed)?,
        })
    }
}

pub fn verify_hybrid(
    key: &HybridPublicKey,
    message: &[u8],
    signature: &HybridSignature,
) -> Result<(), IdentityError> {
    let signed = hybrid_message(message);
    verify_signature(&key.ed25519, &signed, &signature.ed25519)?;
    let pq_key = verifying_key(key.ml_dsa.as_slice())?;
    let encoded = EncodedSignature::<MlDsa65>::try_from(signature.ml_dsa.as_slice())
        .map_err(|_| IdentityError::InvalidPublicKey)?;
    let pq_signature =
        Signature::<MlDsa65>::decode(&encoded).ok_or(IdentityError::InvalidPublicKey)?;
    if pq_key.verify_with_context(&signed, ML_DSA_CONTEXT, &pq_signature) {
        Ok(())
    } else {
        Err(IdentityError::InvalidPublicKey)
    }
}
