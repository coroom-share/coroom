# coroom-crypto: safety

## safety

Safety number between two identities. Two friends compare it aloud or over another channel to check nobody sits
between them (TOFU + comparison, `docs/development/architecture-network.md`). Symmetric: both see the same number.

Derivation: `SHA-512("coroom safety number v1" ‖ min(a, b) ‖ max(a, b))`, keys ordered bytewise. The first 60 digest
bytes are split into 12 blocks of 5 bytes; each block, read as a 40-bit big-endian integer, gives a 5-digit group
(`mod 100000`, as Signal does). Modulo bias is negligible (2⁴⁰ ≫ 10⁵). `value % 100_000` always fits in `u32`.
The derivation is pinned by a test vector (`[0;32]` vs `[0xff;32]` →
`49763 17516 19335 51288 83458 38183 72278 20773 54263 89490 00187 77551`, computed independently with Python
`hashlib.sha512`): changing it would make users stop recognising numbers they already compared.

| Item | Description |
|---|---|
| `SAFETY_NUMBER_GROUPS` (12), `SAFETY_NUMBER_GROUP_DIGITS` (5) | Shape. |
| `LABEL` (crate) | `"coroom safety number v1"`. |
| `SafetyNumber::between(a, b)` | Order-independent. |
| `groups()` | The 12 groups as numbers `0..=99_999`. |
| `digits()` | 60 digits without spaces. |
| `Display` | `12345 67890 …`: 12 zero-padded groups separated by spaces. `Debug` = `SafetyNumber(<display>)`. |
