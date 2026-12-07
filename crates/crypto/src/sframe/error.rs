use std::fmt;

use ::sframe::error::SframeError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaError {
    LeafOutOfRange(u32),
    EpochNotNewer { epoch: u64, newest: u64 },
    EpochCollision(u64),
    NoSendingKey(u32),
    NoOwnLeaf,
    OwnLeafSet { own: u32, wanted: u32 },
    CounterExhausted,
    Malformed,
    UnknownKey(u64),
    Replay { key_id: u64, counter: u64 },
    Authentication,
    Crypto(String),
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MediaError::LeafOutOfRange(leaf) => {
                write!(f, "leaf {leaf} does not fit in the SFrame key id")
            }
            MediaError::EpochNotNewer { epoch, newest } => write!(
                f,
                "epoch {epoch} is not newer than the installed one ({newest})"
            ),
            MediaError::EpochCollision(epoch) => write!(
                f,
                "epoch {epoch} would collide with the previous one in the SFrame key id"
            ),
            MediaError::NoSendingKey(leaf) => write!(f, "no media key to send from leaf {leaf}"),
            MediaError::NoOwnLeaf => {
                f.write_str("the own leaf is not known yet; nothing can be sent")
            }
            MediaError::OwnLeafSet { own, wanted } => write!(
                f,
                "the own leaf is already {own}; it cannot become {wanted}"
            ),
            MediaError::CounterExhausted => {
                f.write_str("the SFrame counter is exhausted; the key must be rotated")
            }
            MediaError::Malformed => f.write_str("malformed SFrame packet"),
            MediaError::UnknownKey(kid) => {
                write!(f, "SFrame key {kid:#x} is unknown or from a retired epoch")
            }
            MediaError::Replay { key_id, counter } => write!(
                f,
                "SFrame packet replayed or too old (key {key_id:#x}, counter {counter})"
            ),
            MediaError::Authentication => {
                f.write_str("the SFrame packet does not authenticate: tampered or from another key")
            }
            MediaError::Crypto(err) => write!(f, "SFrame failure: {err}"),
        }
    }
}

impl std::error::Error for MediaError {}

pub(super) fn crypto_error(err: SframeError) -> MediaError {
    MediaError::Crypto(err.to_string())
}
