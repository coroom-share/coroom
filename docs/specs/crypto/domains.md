# coroom-crypto: domains, domains::signature

## domains

Registry of the domain labels of coroom's cryptography (security review, `docs/development/security.md`). Every derivation (HKDF
salt and `info`, MLS exporter label, HPKE `info` and context, digest prefix) and every message signed by the identity
has its own label. All are listed here, taken from each module's constants (not copies), and the tests check that:

- no label repeats (two uses never derive the same key from the same secret);
- labels of the same input secret and use are not prefixes of each other;
- every `"coroom …"` literal (also with a `0x01`/`0x02` prefix) in the crate's `src/` (recursively, excluding
  `domains`, test-only files `tests.rs`/`tests/`, the part of a file after its first `#[cfg(test)]`, and `hybrid`
  without `pq-sign`) is registered, so a new label cannot slip in unregistered; the bare `"coroom"` (keyring service,
  sealed salt) is allowed and anything containing `coroom-test` (test keyring names) is ignored. The scanner skips
  `//` comments and char/lifetime literals, does not handle raw strings (the crate uses none) and unescapes `\0`, `\n`,
  `\xNN`;
- the messages signed by the identity's Ed25519 key belong to disjoint domains (`SIGNATURE_DOMAINS`): by first byte
  or, if that coincides, by length.

| Item | Description |
|---|---|
| `Use` | `HkdfSalt`, `HkdfInfo`, `MlsExporter` (RFC 9420 §8.5), `HpkeInfo` (prefix of HPKE `info`, RFC 9180), `HpkeExport` (`Context.Export`), `Hash` (SHA-2 prefix), `Signature` (prefix of an identity-signed message), `MlDsaContext` (FIPS 204 context), `Magic` (file header), `AeadAad` (start of the associated data of an AEAD seal). |
| `Label { name, kind, secret, bytes }` | `name` = module and constant; `secret` = input secret it derives from (`None` if it derives no key). |
| `labels()` | All labels: input (pairwise secret), hpke seal / pairwise (HPKE), MLS exporters (sframe, chat), chat image (its own key), safety, sealed (portal secret); with `pq` the X-Wing seed salt (Ed25519 seed) and X-Wing key signature label; with `pq-sign` the ML-DSA seed salt, hybrid prefix, ML-DSA context and ML-DSA key binding prefix. |

## domains::signature

| Item | Description |
|---|---|
| `SignatureDomain { name, first_byte, min_len, max_len }` | Domain of identity-signed messages: allowed first bytes and length range. |
| `admits(message)` | Message may belong to the domain. |
| `disjoint(other)` | No message can belong to both (lengths or first bytes do not overlap). |
| `MAX_HOST_LENGTH` (253) | Max DNS name length (RFC 1035). |
| `DEVICE_CHALLENGE_LENGTH` (32) | Device challenge length. |

`SIGNATURE_DOMAINS`:
- **Device challenge** (`proto::api::challenge_message`): `host ‖ 32 bytes` chosen by the server. The only one
  without its own label (original format, unchanged to keep protocol 7 compatible): separated by its first byte
  (host-name character: ASCII letter/digit or `[` of an IPv6 literal, `COROOM_PUBLIC_HOST`) and its length
  (33..=287 bytes). Finding C-2 of `docs/development/security.md`.
- **Signed X-Wing key**: `"coroom xwing key v1\0" ‖ Ed25519 ‖ X-Wing`, exactly 1268 bytes, first byte `c`.
- **Pairwise offer**: `kem_id (u16 BE) ‖ "coroom pairwise v1\0" ‖ …`; X25519 starts with `0x00` (≥ 117 bytes),
  X-Wing with `0x64` and ≥ 1205 bytes.
- **MLS** (`openmls`, RFC 9420 `SignWithLabel`): `varint(len("MLS 1.0 " ‖ label))` first, so it starts with
  `0x10`–`0x1f` with RFC 9420's labels.
- **TLS 1.3** `CertificateVerify` (QUIC raw public keys): 64 spaces (`0x20`), ≥ 98 bytes.
- **Hybrid signature** (`0x01`, ≥ 28 bytes) and **ML-DSA key binding** (`0x02`, exactly 2006 bytes) (`pq-sign`).
