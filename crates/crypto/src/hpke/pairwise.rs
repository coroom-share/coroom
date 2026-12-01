use ::hpke::aead::AesGcm256;
use ::hpke::kdf::HkdfSha256;
use ::hpke::{Kem as KemTrait, OpModeR, OpModeS, Serializable as _};

use super::keys::{X25519Kem, encapped_key, public_key, x25519_private, x25519_public_key};
#[cfg(feature = "pq")]
use super::keys::{XWingKem, xwing_private};
use super::{
    HpkeError, Kem, PAIRWISE_EXPORT_CONTEXT, PAIRWISE_LABEL, PAIRWISE_SECRET_LENGTH,
    PairwiseSecret, RecipientKey, check_len, crypto_error, encode_kem_enc, labeled, split_kem_enc,
};
use crate::identity::{Identity, PUBLIC_KEY_LENGTH, SIGNATURE_LENGTH, verify_signature};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairwiseOffer {
    pub kem: Kem,
    pub enc: Vec<u8>,
    pub signature: [u8; SIGNATURE_LENGTH],
}

impl PairwiseOffer {
    pub fn to_bytes(&self) -> Vec<u8> {
        encode_kem_enc(self.kem, &self.enc, &self.signature)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<PairwiseOffer, HpkeError> {
        let (kem, enc, rest) = split_kem_enc(bytes)?;
        let signature: [u8; SIGNATURE_LENGTH] =
            rest.try_into().map_err(|_| HpkeError::Malformed)?;
        Ok(PairwiseOffer {
            kem,
            enc: enc.to_vec(),
            signature,
        })
    }
}

pub(crate) fn pairwise_info(
    initiator: &[u8; PUBLIC_KEY_LENGTH],
    responder: &[u8; PUBLIC_KEY_LENGTH],
    info: &[u8],
) -> Vec<u8> {
    labeled(PAIRWISE_LABEL, &[initiator, responder, info])
}

pub(crate) fn offer_message(kem: Kem, hpke_info: &[u8], enc: &[u8]) -> Vec<u8> {
    labeled(&kem.id().to_be_bytes(), &[hpke_info, enc])
}

fn export_as_sender<K: KemTrait>(
    pk: &[u8],
    info: &[u8],
    secret: &mut [u8],
) -> Result<Vec<u8>, HpkeError> {
    let pk = public_key::<K>(pk)?;
    let (enc, ctx) = ::hpke::setup_sender::<AesGcm256, HkdfSha256, K>(&OpModeS::Base, &pk, info)
        .map_err(crypto_error)?;
    ctx.export(PAIRWISE_EXPORT_CONTEXT, secret)
        .map_err(crypto_error)?;
    Ok(enc.to_bytes().to_vec())
}

fn export_as_receiver<K: KemTrait>(
    sk: &K::PrivateKey,
    enc: &[u8],
    info: &[u8],
    secret: &mut [u8],
) -> Result<(), HpkeError> {
    let enc = encapped_key::<K>(enc)?;
    let ctx = ::hpke::setup_receiver::<AesGcm256, HkdfSha256, K>(&OpModeR::Base, sk, &enc, info)
        .map_err(|_| HpkeError::OpenFailed)?;
    ctx.export(PAIRWISE_EXPORT_CONTEXT, secret)
        .map_err(crypto_error)
}

pub fn derive_pairwise_secret(
    identity: &Identity,
    peer: &RecipientKey,
    info: &[u8],
) -> Result<(PairwiseOffer, PairwiseSecret), HpkeError> {
    check_len(info)?;
    let hpke_info = pairwise_info(&identity.public_key(), peer.identity_key(), info);
    let mut secret = PairwiseSecret::new([0u8; PAIRWISE_SECRET_LENGTH]);
    let enc = match peer {
        RecipientKey::Identity(peer) => {
            export_as_sender::<X25519Kem>(&x25519_public_key(peer)?, &hpke_info, secret.as_mut())?
        }
        #[cfg(feature = "pq")]
        RecipientKey::XWing { key, .. } => {
            export_as_sender::<XWingKem>(key.as_slice(), &hpke_info, secret.as_mut())?
        }
    };
    let kem = peer.kem();
    let signature = identity.sign(&offer_message(kem, &hpke_info, &enc));
    let offer = PairwiseOffer {
        kem,
        enc,
        signature,
    };
    Ok((offer, secret))
}

pub fn accept_pairwise_secret(
    identity: &Identity,
    initiator: &[u8; PUBLIC_KEY_LENGTH],
    offer: &PairwiseOffer,
    info: &[u8],
) -> Result<PairwiseSecret, HpkeError> {
    check_len(info)?;
    let hpke_info = pairwise_info(initiator, &identity.public_key(), info);
    verify_signature(
        initiator,
        &offer_message(offer.kem, &hpke_info, &offer.enc),
        &offer.signature,
    )
    .map_err(|_| HpkeError::BadOfferSignature)?;
    let mut secret = PairwiseSecret::new([0u8; PAIRWISE_SECRET_LENGTH]);
    match offer.kem {
        Kem::X25519 => export_as_receiver::<X25519Kem>(
            &x25519_private(identity)?,
            &offer.enc,
            &hpke_info,
            secret.as_mut(),
        )?,
        #[cfg(feature = "pq")]
        Kem::XWing => export_as_receiver::<XWingKem>(
            &xwing_private(identity)?,
            &offer.enc,
            &hpke_info,
            secret.as_mut(),
        )?,
    }
    Ok(secret)
}
