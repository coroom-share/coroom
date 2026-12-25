pub mod api;
pub mod audio;
pub mod blob;
pub mod codec;
pub mod control;
pub mod hex;
pub mod hid;
pub mod input;
pub mod media;
pub mod relay;
pub mod signal;
pub mod update;
pub mod video;

pub const PROTOCOL_VERSION: u16 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Alpn {
    Http3,
    P2p,
}

impl Alpn {
    pub const ALL: [Alpn; 2] = [Alpn::Http3, Alpn::P2p];

    pub const fn as_str(self) -> &'static str {
        match self {
            Alpn::Http3 => "h3",
            Alpn::P2p => "coroom-p2p/1",
        }
    }

    pub const fn as_bytes(self) -> &'static [u8] {
        self.as_str().as_bytes()
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Alpn> {
        Alpn::ALL.into_iter().find(|alpn| alpn.as_bytes() == bytes)
    }
}
