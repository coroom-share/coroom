mod cipher;
mod error;
mod window;

pub use cipher::{InputCipher, Opened};
pub use error::InputCryptoError;

pub const REPLAY_WINDOW: u64 = 256;

pub const HEADER_LEN: usize = 9;

pub const TAG_LEN: usize = 16;

pub const OVERHEAD: usize = HEADER_LEN + TAG_LEN;

pub(crate) const SALT: &[u8] = b"coroom input v1";
pub(crate) const GUEST_TO_HOST: &[u8] = "coroom input v1 guest→host".as_bytes();
pub(crate) const HOST_TO_GUEST: &[u8] = "coroom input v1 host→guest".as_bytes();
pub(crate) const KEY_ID: &[u8] = b"coroom input v1 key id";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Host,
    Guest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    Stream = 0,
    Datagram = 1,
}

impl Channel {
    const fn index(self) -> usize {
        self as usize
    }

    fn from_byte(byte: u8) -> Option<Channel> {
        match byte {
            0 => Some(Channel::Stream),
            1 => Some(Channel::Datagram),
            _ => None,
        }
    }
}
