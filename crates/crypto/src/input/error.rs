use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputCryptoError {
    Malformed,
    OpenFailed,
    Replayed(u64),
    TooOld(u64),
    SequenceReused { seq: u64, next: u64 },
    Crypto(String),
}

impl fmt::Display for InputCryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputCryptoError::Malformed => f.write_str("malformed encrypted input message"),
            InputCryptoError::OpenFailed => f.write_str(
                "could not open the input: another key, another direction or tampered data",
            ),
            InputCryptoError::Replayed(seq) => write!(f, "replayed input (sequence {seq})"),
            InputCryptoError::TooOld(seq) => write!(f, "input too old (sequence {seq})"),
            InputCryptoError::SequenceReused { seq, next } => {
                write!(f, "input sequence {seq} reused (the next one is {next})")
            }
            InputCryptoError::Crypto(err) => write!(f, "input encryption failure: {err}"),
        }
    }
}

impl std::error::Error for InputCryptoError {}
