use serde::{Deserialize, Serialize};

mod error;

pub use error::ProtoError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum Track {
    Video = 0,
    Audio = 1,
    Voice = 2,
    Input = 3,
    Control = 4,
    Probe = 5,
}

impl Track {
    pub const ALL: [Track; 6] = [
        Track::Video,
        Track::Audio,
        Track::Voice,
        Track::Input,
        Track::Control,
        Track::Probe,
    ];

    pub const fn id(self) -> u8 {
        self as u8
    }

    pub const fn from_id(id: u8) -> Option<Track> {
        match id {
            0 => Some(Track::Video),
            1 => Some(Track::Audio),
            2 => Some(Track::Voice),
            3 => Some(Track::Input),
            4 => Some(Track::Control),
            5 => Some(Track::Probe),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectHeader {
    pub track: Track,
    pub flags: u8,
    pub group: u32,
    pub object: u16,
    pub object_count: u16,
    pub payload_len: u16,
    pub epoch_hint: u16,
}

impl ObjectHeader {
    pub const VERSION: u8 = 2;
    pub const LEN: usize = 16;
    pub const MAX_PACKET: usize = 1200;
    pub const MAX_PAYLOAD: usize = Self::MAX_PACKET - Self::LEN;
    pub const KEYFRAME: u8 = 0b0000_0001;
    pub const LAST_OBJECT: u8 = 0b0000_0010;
    pub const REPAIR: u8 = 0b0000_0100;
    pub const KNOWN_FLAGS: u8 = Self::KEYFRAME | Self::LAST_OBJECT | Self::REPAIR;

    pub const fn is_keyframe(&self) -> bool {
        self.flags & Self::KEYFRAME != 0
    }

    pub const fn is_last_object(&self) -> bool {
        self.flags & Self::LAST_OBJECT != 0
    }

    pub const fn is_repair(&self) -> bool {
        self.flags & Self::REPAIR != 0
    }

    pub fn write_to(&self, out: &mut [u8; Self::LEN]) {
        out[0] = Self::VERSION;
        out[1] = self.track.id();
        out[2] = self.flags;
        out[3] = 0;
        out[4..8].copy_from_slice(&self.group.to_be_bytes());
        out[8..10].copy_from_slice(&self.object.to_be_bytes());
        out[10..12].copy_from_slice(&self.object_count.to_be_bytes());
        out[12..14].copy_from_slice(&self.payload_len.to_be_bytes());
        out[14..16].copy_from_slice(&self.epoch_hint.to_be_bytes());
    }

    pub fn to_bytes(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        self.write_to(&mut out);
        out
    }

    pub fn parse(bytes: &[u8]) -> Result<ObjectHeader, ProtoError> {
        let Some(raw) = bytes.first_chunk::<{ Self::LEN }>() else {
            return Err(ProtoError::Truncated {
                needed: Self::LEN,
                available: bytes.len(),
            });
        };
        if raw[0] != Self::VERSION {
            return Err(ProtoError::UnsupportedVersion(raw[0]));
        }
        let track = Track::from_id(raw[1]).ok_or(ProtoError::UnknownTrack(raw[1]))?;
        let flags = raw[2];
        if flags & !Self::KNOWN_FLAGS != 0 {
            return Err(ProtoError::UnknownFlags(flags));
        }
        let u16_at = |at: usize| u16::from_be_bytes([raw[at], raw[at + 1]]);
        let header = ObjectHeader {
            track,
            flags,
            group: u32::from_be_bytes([raw[4], raw[5], raw[6], raw[7]]),
            object: u16_at(8),
            object_count: u16_at(10),
            payload_len: u16_at(12),
            epoch_hint: u16_at(14),
        };
        if header.object_count == 0 {
            return Err(ProtoError::ZeroObjectCount);
        }
        if usize::from(header.payload_len) > Self::MAX_PAYLOAD {
            return Err(ProtoError::PayloadTooLarge(header.payload_len));
        }
        if header.is_repair() {
            if header.is_last_object() {
                return Err(ProtoError::Inconsistent(
                    "a repair object cannot be the last source object",
                ));
            }
        } else {
            if header.object >= header.object_count {
                return Err(ProtoError::ObjectIndexOutOfRange {
                    index: header.object,
                    count: header.object_count,
                });
            }
            if header.is_last_object() != (header.object + 1 == header.object_count) {
                return Err(ProtoError::Inconsistent(
                    "the last-object flag does not match its index",
                ));
            }
        }
        Ok(header)
    }

    pub fn parse_datagram(bytes: &[u8]) -> Result<(ObjectHeader, &[u8]), ProtoError> {
        let header = Self::parse(bytes)?;
        let expected = Self::LEN + usize::from(header.payload_len);
        if bytes.len() < expected {
            return Err(ProtoError::Truncated {
                needed: expected,
                available: bytes.len(),
            });
        }
        if bytes.len() > expected {
            return Err(ProtoError::Inconsistent(
                "the datagram is longer than its announced payload",
            ));
        }
        Ok((header, &bytes[Self::LEN..]))
    }
}
