use coroom_transport::crypto::hpke::{HpkeError, Kem, PairwiseOffer, RecipientKey};

pub const COMMIT: u8 = 0x01;
pub const WELCOME: u8 = 0x02;
pub const HOST_PQ_KEY: u8 = 0x03;
pub const PAIRWISE_OFFER: u8 = 0x04;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payload<'a> {
    Commit(&'a [u8]),
    Welcome(&'a [u8]),
    HostPqKey(&'a [u8]),
    PairwiseOffer(&'a [u8]),
}

impl<'a> Payload<'a> {
    pub fn decode(payload: &'a [u8]) -> Option<Payload<'a>> {
        let (&kind, body) = payload.split_first()?;
        if body.is_empty() {
            return None;
        }
        Some(match kind {
            COMMIT => Payload::Commit(body),
            WELCOME => Payload::Welcome(body),
            HOST_PQ_KEY => Payload::HostPqKey(body),
            PAIRWISE_OFFER => Payload::PairwiseOffer(body),
            _ => return None,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let (kind, body) = match self {
            Payload::Commit(body) => (COMMIT, body),
            Payload::Welcome(body) => (WELCOME, body),
            Payload::HostPqKey(body) => (HOST_PQ_KEY, body),
            Payload::PairwiseOffer(body) => (PAIRWISE_OFFER, body),
        };
        let mut out = Vec::with_capacity(1 + body.len());
        out.push(kind);
        out.extend_from_slice(body);
        out
    }
}

pub fn require_pq_offer(offer: &PairwiseOffer) -> Result<(), HpkeError> {
    if offer.kem == Kem::XWing {
        Ok(())
    } else {
        Err(HpkeError::UnsupportedKem(offer.kem.id()))
    }
}

pub fn host_recipient(host_pk: [u8; 32], signed_key: &[u8]) -> Result<RecipientKey, HpkeError> {
    RecipientKey::from_signed_pq_key(host_pk, signed_key)
}

pub fn pairwise_info(room_code: &str) -> Vec<u8> {
    let mut info = b"coroom input v1\0".to_vec();
    info.extend_from_slice(room_code.as_bytes());
    info
}
