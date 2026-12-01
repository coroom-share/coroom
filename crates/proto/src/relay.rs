mod frame;
#[cfg(test)]
mod tests;

pub use frame::{ErrorCode, Frame};

pub mod kind {
    pub const ALLOCATE: u8 = 0x20;
    pub const CHALLENGE: u8 = 0x21;
    pub const BIND: u8 = 0x22;
    pub const BOUND: u8 = 0x23;
    pub const ERROR: u8 = 0x24;
    pub const DATA: u8 = 0x30;
    pub const REFRESH: u8 = 0x31;
    pub const REFRESHED: u8 = 0x32;
}

pub const TOKEN_ID_LEN: usize = 16;
pub const COOKIE_LEN: usize = 16;
pub const MAC_LEN: usize = 16;
pub const DATA_HEADER: usize = 5;
pub const ALLOCATE_LEN: usize = 1 + 2 + TOKEN_ID_LEN + COOKIE_LEN;

pub fn is_relay_frame(packet: &[u8]) -> bool {
    packet.first().is_some_and(|byte| byte & 0xC0 == 0)
}

fn array<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at + N)?.try_into().ok()
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    array(bytes, at).map(u16::from_be_bytes)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    array(bytes, at).map(u32::from_be_bytes)
}

pub fn data_header(peer: u32) -> [u8; DATA_HEADER] {
    let [a, b, c, d] = peer.to_be_bytes();
    [kind::DATA, a, b, c, d]
}

pub fn data_peer(frame: &[u8]) -> Option<u32> {
    (frame.first() == Some(&kind::DATA))
        .then(|| u32_at(frame, 1))
        .flatten()
}

pub fn set_data_peer(frame: &mut [u8], peer: u32) {
    if let Some(field) = frame.get_mut(1..DATA_HEADER) {
        field.copy_from_slice(&peer.to_be_bytes());
    }
}

pub fn bind_message(token_id: &[u8; TOKEN_ID_LEN], cookie: &[u8; COOKIE_LEN]) -> Vec<u8> {
    [b"coroom relay bind".as_slice(), token_id, cookie].concat()
}

pub fn bound_message(cookie: &[u8; COOKIE_LEN], peer: u32, lifetime_s: u16) -> Vec<u8> {
    [
        b"coroom relay bound".as_slice(),
        cookie,
        &peer.to_be_bytes(),
        &lifetime_s.to_be_bytes(),
    ]
    .concat()
}
