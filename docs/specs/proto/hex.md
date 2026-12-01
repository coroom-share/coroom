# coroom-proto: hex

## hex

Lowercase hexadecimal for API keys, signatures, challenges and tokens.

- `encode(&[u8]) -> String`: lowercase hex.
- `decode(&str) -> Option<Vec<u8>>`: accepts upper or lower case; `None` on odd length or non-hex.
- `decode_array::<N>(&str) -> Option<[u8; N]>`: exactly `N` bytes, `None` otherwise.
