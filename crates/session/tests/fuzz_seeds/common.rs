use std::fs;
use std::path::PathBuf;

use coroom_session::transport::proto::codec;

pub const PAD_DESCRIPTOR: &[u8] = &[
    0x05, 0x01, 0x09, 0x05, 0xa1, 0x01, 0x85, 0x01, 0x05, 0x09, 0x19, 0x01, 0x29, 0x08, 0x15, 0x00,
    0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x15, 0x00,
    0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x02, 0x81, 0x02, 0xc0,
];

pub fn chunks<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(&(part.len() as u16).to_be_bytes());
        out.extend_from_slice(part);
    }
    out
}

pub fn prefixed(first: &[u8], rest: &[u8]) -> Vec<u8> {
    let mut out = first.to_vec();
    out.extend_from_slice(rest);
    out
}

pub fn frame<T: serde::Serialize>(message: &T) -> Vec<u8> {
    codec::encode(message).expect("encode")
}

pub fn json<T: serde::Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).expect("JSON")
}

pub struct Seeds {
    pub root: PathBuf,
    pub written: usize,
}

impl Seeds {
    pub fn write(&mut self, target: &str, name: &str, bytes: &[u8]) {
        let dir = self.root.join(target);
        fs::create_dir_all(&dir).expect("seed directory");
        fs::write(dir.join(name), bytes).expect("seed");
        self.written += 1;
    }
}
