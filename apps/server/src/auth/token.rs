use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use coroom_transport::proto::hex;
use coroom_transport::proto::signal::ROOM_CODE_ALPHABET;

pub fn random_bytes<const N: usize>() -> Option<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes)
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

pub fn new_token() -> Option<(String, [u8; 32])> {
    let token = hex::encode(&random_bytes::<32>()?);
    let hash = token_hash(&token);
    Some((token, hash))
}

pub fn token_hash(token: &str) -> [u8; 32] {
    sha256(token.trim().as_bytes())
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

pub fn new_invitation_code() -> Option<String> {
    let bytes = random_bytes::<12>()?;
    let chars: Vec<char> = bytes
        .iter()
        .map(|b| char::from(ROOM_CODE_ALPHABET[usize::from(b & 31)]))
        .collect();
    Some(
        chars
            .chunks(4)
            .map(|chunk| chunk.iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("-"),
    )
}

pub fn normalize_invitation_code(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

pub fn invitation_hash(code: &str) -> [u8; 32] {
    sha256(normalize_invitation_code(code).as_bytes())
}
