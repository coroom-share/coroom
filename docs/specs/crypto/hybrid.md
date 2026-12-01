# coroom-crypto: hybrid, hybrid::keys, hybrid::sign

## hybrid

Hybrid identity signature: Ed25519 + ML-DSA-65 (FIPS 204), behind the `pq-sign` feature. Evaluation
(`docs/development/security.md`, "Post-quantum signatures"): RustCrypto's `ml-dsa` 0.1 is stable (final FIPS 204, no independent
audit), so the identity can have a post-quantum half without storing anything else:

- **ML-DSA-65 key**: its 32-byte seed (`ξ` of `ML-DSA.KeyGen_internal`) is derived from the Ed25519 seed with
  `HKDF-SHA256(salt = "coroom ml-dsa-65 v1", ikm = seed)` (empty info), like X-Wing's (`crate::hpke`).
- **Hybrid signature** (`Identity::sign_hybrid`): both halves sign the same message
  `0x01 ‖ "coroom hybrid signature v1" ‖ 0x00 ‖ m` (ML-DSA additionally with FIPS 204 context `"coroom identity v1"`,
  deterministic signing); `verify_hybrid` requires both. The prefix starts with `0x01`, a byte no other
  identity-signed message starts with (`crate::domains`), so the Ed25519 half is not a classic signature of anything
  else.
- **Binding to the identity**: `HybridPublicKey` carries the ML-DSA key signed with Ed25519
  (`0x02 ‖ "coroom ml-dsa key v1" ‖ 0x00 ‖ Ed25519 ‖ ML-DSA`), so whoever only knows the Ed25519 fingerprint (safety
  number) can check it, like the X-Wing key.

No wire protocol uses it yet (it would change the MLS `KeyPackage` and device challenge formats): ready for when the
MLS suite with ML-DSA and its safety number are defined.

| Item | Description |
|---|---|
| `ML_DSA_PUBLIC_KEY_LENGTH` (1952), `ML_DSA_SIGNATURE_LENGTH` (3309) | Encoded FIPS 204 sizes. |
| `HYBRID_SIGNATURE_LENGTH` | Ed25519 (64) ‖ ML-DSA-65. |
| `HYBRID_PUBLIC_KEY_LENGTH` | Ed25519 ‖ ML-DSA-65 ‖ binding Ed25519 signature. |
| `ML_DSA_SEED_SALT`, `HYBRID_SIGNATURE_PREFIX`, `ML_DSA_CONTEXT`, `ML_DSA_KEY_BINDING_PREFIX` (crate) | Labels above. |
| `hybrid_message(m)` (crate) | Prefix ‖ m: what both halves sign. |

## hybrid::keys

| Item | Description |
|---|---|
| `PqSigningKey` | ML-DSA-65 signing key derived from an identity; wiped on drop; `Debug` hides it. `public_key()` encoded. Internal `sign` errors map to `IdentityError::Pkcs8` (context too long). |
| `HybridPublicKey { ed25519, ml_dsa, binding }` | `to_bytes` = `ed25519 ‖ ml_dsa ‖ binding`; `from_bytes` checks length, that the binding is a valid Ed25519 signature by `ed25519`, and that the ML-DSA key decodes (`InvalidPublicKey` otherwise); `fingerprint` = SHA-256 hex of `ed25519 ‖ ml_dsa`. |
| `HybridSignature { ed25519, ml_dsa }` | `to_bytes` = `ed25519 ‖ ml_dsa`; `from_bytes` checks length. `Debug` hides contents. |

## hybrid::sign

| Item | Description |
|---|---|
| `Identity::pq_signing_key` | Deterministic ML-DSA-65 key for the identity. |
| `Identity::hybrid_public_key` | Hybrid public key with the ML-DSA key bound by Ed25519. |
| `Identity::sign_hybrid(m)` | Ed25519 + ML-DSA-65 over the prefixed message. |
| `verify_hybrid(key, m, sig)` | **Both** halves must be valid; `InvalidPublicKey` otherwise. |
