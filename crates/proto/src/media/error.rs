use std::fmt;

use super::ObjectHeader;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtoError {
    Truncated { needed: usize, available: usize },
    UnsupportedVersion(u8),
    UnknownTrack(u8),
    UnknownFlags(u8),
    ZeroObjectCount,
    ObjectIndexOutOfRange { index: u16, count: u16 },
    PayloadTooLarge(u16),
    Inconsistent(&'static str),
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtoError::Truncated { needed, available } => write!(
                f,
                "truncated packet: {needed} bytes needed, {available} available"
            ),
            ProtoError::UnsupportedVersion(version) => {
                write!(f, "unsupported media header version: {version}")
            }
            ProtoError::UnknownTrack(track) => write!(f, "unknown media track: {track}"),
            ProtoError::UnknownFlags(flags) => {
                write!(f, "undefined media flags: {flags:#010b}")
            }
            ProtoError::ZeroObjectCount => f.write_str("the group announces zero objects"),
            ProtoError::ObjectIndexOutOfRange { index, count } => {
                write!(f, "object {index} out of range ({count} objects)")
            }
            ProtoError::PayloadTooLarge(len) => write!(
                f,
                "{len}-byte payload, the maximum is {}",
                ObjectHeader::MAX_PAYLOAD
            ),
            ProtoError::Inconsistent(what) => write!(f, "inconsistent object: {what}"),
        }
    }
}

impl std::error::Error for ProtoError {}
