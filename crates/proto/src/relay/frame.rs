use super::{
    COOKIE_LEN, DATA_HEADER, MAC_LEN, TOKEN_ID_LEN, array, data_header, kind, u16_at, u32_at,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    Version,
    UnknownToken,
    BadSignature,
    NotBound,
    Quota,
    Other(u8),
}

impl ErrorCode {
    pub(super) fn to_byte(self) -> u8 {
        match self {
            ErrorCode::Version => 1,
            ErrorCode::UnknownToken => 2,
            ErrorCode::BadSignature => 3,
            ErrorCode::NotBound => 4,
            ErrorCode::Quota => 5,
            ErrorCode::Other(code) => code,
        }
    }

    pub(super) fn from_byte(byte: u8) -> Self {
        match byte {
            1 => ErrorCode::Version,
            2 => ErrorCode::UnknownToken,
            3 => ErrorCode::BadSignature,
            4 => ErrorCode::NotBound,
            5 => ErrorCode::Quota,
            other => ErrorCode::Other(other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame<'a> {
    Allocate {
        version: u16,
        token_id: [u8; TOKEN_ID_LEN],
    },
    Challenge {
        token_id: [u8; TOKEN_ID_LEN],
        cookie: [u8; COOKIE_LEN],
    },
    Bind {
        version: u16,
        token_id: [u8; TOKEN_ID_LEN],
        cookie: [u8; COOKIE_LEN],
        mac: [u8; MAC_LEN],
    },
    Bound {
        cookie: [u8; COOKIE_LEN],
        peer: u32,
        lifetime_s: u16,
        mac: [u8; MAC_LEN],
    },
    Error(ErrorCode),
    Data {
        peer: u32,
        packet: &'a [u8],
    },
    Refresh,
    Refreshed,
}

impl<'a> Frame<'a> {
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        Some(match *bytes.first()? {
            kind::ALLOCATE if bytes.len() >= super::ALLOCATE_LEN => Frame::Allocate {
                version: u16_at(bytes, 1)?,
                token_id: array(bytes, 3)?,
            },
            kind::CHALLENGE => Frame::Challenge {
                token_id: array(bytes, 1)?,
                cookie: array(bytes, 1 + TOKEN_ID_LEN)?,
            },
            kind::BIND => Frame::Bind {
                version: u16_at(bytes, 1)?,
                token_id: array(bytes, 3)?,
                cookie: array(bytes, 3 + TOKEN_ID_LEN)?,
                mac: array(bytes, 3 + TOKEN_ID_LEN + COOKIE_LEN)?,
            },
            kind::BOUND => Frame::Bound {
                cookie: array(bytes, 1)?,
                peer: u32_at(bytes, 1 + COOKIE_LEN)?,
                lifetime_s: u16_at(bytes, 5 + COOKIE_LEN)?,
                mac: array(bytes, 7 + COOKIE_LEN)?,
            },
            kind::ERROR => Frame::Error(ErrorCode::from_byte(*bytes.get(1)?)),
            kind::DATA => Frame::Data {
                peer: u32_at(bytes, 1)?,
                packet: bytes.get(DATA_HEADER..)?,
            },
            kind::REFRESH => Frame::Refresh,
            kind::REFRESHED => Frame::Refreshed,
            _ => return None,
        })
    }

    pub fn encode_into(&self, out: &mut Vec<u8>) {
        match *self {
            Frame::Allocate { version, token_id } => {
                out.push(kind::ALLOCATE);
                out.extend_from_slice(&version.to_be_bytes());
                out.extend_from_slice(&token_id);
                out.extend_from_slice(&[0; COOKIE_LEN]);
            }
            Frame::Challenge { token_id, cookie } => {
                out.push(kind::CHALLENGE);
                out.extend_from_slice(&token_id);
                out.extend_from_slice(&cookie);
            }
            Frame::Bind {
                version,
                token_id,
                cookie,
                mac,
            } => {
                out.push(kind::BIND);
                out.extend_from_slice(&version.to_be_bytes());
                out.extend_from_slice(&token_id);
                out.extend_from_slice(&cookie);
                out.extend_from_slice(&mac);
            }
            Frame::Bound {
                cookie,
                peer,
                lifetime_s,
                mac,
            } => {
                out.push(kind::BOUND);
                out.extend_from_slice(&cookie);
                out.extend_from_slice(&peer.to_be_bytes());
                out.extend_from_slice(&lifetime_s.to_be_bytes());
                out.extend_from_slice(&mac);
            }
            Frame::Error(code) => out.extend_from_slice(&[kind::ERROR, code.to_byte()]),
            Frame::Data { peer, packet } => {
                out.extend_from_slice(&data_header(peer));
                out.extend_from_slice(packet);
            }
            Frame::Refresh => out.push(kind::REFRESH),
            Frame::Refreshed => out.push(kind::REFRESHED),
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode_into(&mut out);
        out
    }
}
