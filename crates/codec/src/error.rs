use std::fmt;

use crate::{Backend, DecoderBackend};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    Unsupported(String),
    GpuImport(String),
    MissingReference,
    Backend(String),
    BackendUnavailable(Backend),
    DecoderUnavailable(DecoderBackend),
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodecError::BackendUnavailable(backend) => {
                write!(f, "the {backend} encoder is not available on this computer")
            }
            CodecError::DecoderUnavailable(backend) => {
                write!(f, "the {backend} decoder is not available on this computer")
            }
            CodecError::Unsupported(what) => write!(f, "unsupported configuration: {what}"),
            CodecError::GpuImport(what) => write!(
                f,
                "the encoder cannot read the GPU images of the capture: {what}"
            ),
            CodecError::MissingReference => f.write_str("a reference frame is missing"),
            CodecError::Backend(what) => write!(f, "video backend error: {what}"),
        }
    }
}

impl std::error::Error for CodecError {}
