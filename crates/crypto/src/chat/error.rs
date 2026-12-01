use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatCryptoError {
    UnknownEpoch(u64),
    NoKey,
    StaleEpoch { epoch: u64, newest: u64 },
    Replayed { epoch: u64, leaf: u32, counter: u64 },
    Exhausted,
    Seal,
    Corrupt,
}

impl fmt::Display for ChatCryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatCryptoError::UnknownEpoch(epoch) => write!(f, "no chat key for epoch {epoch}"),
            ChatCryptoError::NoKey => f.write_str("no chat key yet"),
            ChatCryptoError::StaleEpoch { epoch, newest } => write!(
                f,
                "chat epoch {epoch} is not newer than the installed epoch {newest}"
            ),
            ChatCryptoError::Replayed {
                epoch,
                leaf,
                counter,
            } => write!(
                f,
                "replayed chat message (epoch {epoch}, leaf {leaf}, counter {counter})"
            ),
            ChatCryptoError::Exhausted => f.write_str("chat counter exhausted"),
            ChatCryptoError::Seal => f.write_str("could not encrypt the chat message"),
            ChatCryptoError::Corrupt => f.write_str("the chat message could not be authenticated"),
        }
    }
}

impl std::error::Error for ChatCryptoError {}
