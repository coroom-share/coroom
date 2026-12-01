pub(super) fn umd_version(version: i64) -> String {
    let bits = version as u64;
    format!(
        "{}.{}.{}.{}",
        (bits >> 48) & 0xffff,
        (bits >> 32) & 0xffff,
        (bits >> 16) & 0xffff,
        bits & 0xffff
    )
}

pub(super) fn utf16_until_nul(text: &[u16]) -> String {
    let end = text
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

pub(super) fn utf16_units(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect()
}

pub(super) fn reg_multi_sz(bytes: &[u8]) -> Vec<String> {
    utf16_units(bytes)
        .split(|&unit| unit == 0)
        .filter(|text| !text.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}
