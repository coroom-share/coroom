use std::fmt;

use serde::{Deserialize, Serialize};

use crate::control::{CHAT_ANIMATION_MAX_BYTES, CHAT_IMAGE_ID_LEN, CHAT_TAG_LEN};

pub const BLOB_ID_LEN: usize = CHAT_IMAGE_ID_LEN;

pub const BLOB_MAX_LEN: u32 = (CHAT_ANIMATION_MAX_BYTES + CHAT_TAG_LEN) as u32;

pub const BLOB_FRAME_MAX: usize = 32;

pub type BlobId = [u8; BLOB_ID_LEN];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlobRequest {
    Put { id: BlobId, len: u32 },
    Get { id: BlobId },
}

impl BlobRequest {
    pub fn within_limits(&self) -> bool {
        match self {
            BlobRequest::Put { len, .. } => (1..=BLOB_MAX_LEN).contains(len),
            BlobRequest::Get { .. } => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlobReply {
    Stored,
    Found { len: u32 },
    Refused(BlobRefusal),
}

impl BlobReply {
    pub fn within_limits(&self) -> bool {
        match self {
            BlobReply::Found { len } => (1..=BLOB_MAX_LEN).contains(len),
            BlobReply::Stored | BlobReply::Refused(_) => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlobRefusal {
    NotAllowed,
    TooLarge,
    Busy,
    Full,
    Unknown,
    Duplicate,
}

impl fmt::Display for BlobRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BlobRefusal::NotAllowed => "not allowed yet",
            BlobRefusal::TooLarge => "it is too large",
            BlobRefusal::Busy => "too many transfers at once",
            BlobRefusal::Full => "too many uploads waiting for their message",
            BlobRefusal::Unknown => "it is no longer available",
            BlobRefusal::Duplicate => "that identifier is already in use",
        })
    }
}
