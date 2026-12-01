use std::fmt;

use super::MAX_INFO_LENGTH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HpkeError {
    InvalidPublicKey,
    BadKeySignature,
    BadOfferSignature,
    UnsupportedKem(u16),
    Malformed,
    TooLong,
    OpenFailed,
    Crypto(String),
}

impl fmt::Display for HpkeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HpkeError::InvalidPublicKey => f.write_str("invalid HPKE public key"),
            HpkeError::BadKeySignature => {
                f.write_str("the published X-Wing key is not signed by that identity")
            }
            HpkeError::BadOfferSignature => {
                f.write_str("the pairwise key offer is not signed by the peer")
            }
            HpkeError::UnsupportedKem(id) => write!(f, "unsupported HPKE KEM: {id:#06x}"),
            HpkeError::Malformed => f.write_str("malformed HPKE message"),
            HpkeError::TooLong => write!(f, "HPKE info or aad exceed {MAX_INFO_LENGTH} bytes"),
            HpkeError::OpenFailed => f.write_str(
                "could not open the HPKE message: another recipient, another context or tampered data",
            ),
            HpkeError::Crypto(err) => write!(f, "HPKE failure: {err}"),
        }
    }
}

impl std::error::Error for HpkeError {}
