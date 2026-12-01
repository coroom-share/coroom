# coroom-crypto: hpke, hpke::error, hpke::kem, hpke::keys, hpke::sealing, hpke::pairwise

## hpke

Pairwise encryption and keys with HPKE (RFC 9180), base mode.

Design:
- Classic suite: `DHKEM(X25519, HKDF-SHA256)`, `HKDF-SHA256`, `AES-256-GCM`. Each peer's HPKE keys
  are its `Identity` keys converted to X25519 with the standard Ed25519 → X25519 conversion (the one
  libsodium and age use):
  - private: low 32 bytes of `SHA-512(Ed25519 seed)` unreduced (`SigningKey::to_scalar_bytes`);
    X25519 clamps them the same as Ed25519, so the scalar is the signing one;
  - public: Edwards → Montgomery birational map `u = (1 + y) / (1 − y)` (`VerifyingKey::to_montgomery`).
  Knowing a peer's identity key is enough to seal to it. (Reusing the signing key for a KEM is safe in
  this specific case: <https://eprint.iacr.org/2021/509>.)
- **X-Wing** (X25519 + ML-KEM-768, `draft-connolly-cfrg-xwing-kem`; HPKE id `0x647a` from
  `draft-ietf-hpke-pq`), behind feature `pq` (default): `hpke` 0.14 ships it as a KEM (on stable
  `x-wing` 0.1 and `ml-kem` 0.3), so the API is the same. An ML-KEM public key cannot be derived
  from an Ed25519 key, so each peer publishes its X-Wing key (1216 B) **signed by its identity**
  (`signed_pq_key`); the X-Wing private seed is derived from the identity with
  `HKDF-SHA256(salt = "coroom xwing v1", ikm = Ed25519 seed)`, so nothing else is stored. It is an
  IETF draft: the declared fallback (`docs/development/architecture-stack.md`) is plain X25519 with the same code
  (`RecipientKey::Identity`), used when the peer has not published an X-Wing key or without `pq`.
- `info` is always prefixed with a coroom domain label.

**Pairwise secret** (`derive_pairwise_secret`): with HPKE one side encapsulates and the other
decapsulates, so there is an initiator. Protocol: the **guest initiates** towards the host (whose key
it knows from `Joined`, plus its signed X-Wing key if published), sends the `PairwiseOffer`
(encapsulation signed with its identity) over signalling, and both export the same secret with the
HPKE exporter (`Context.Export`). The host accepts it with `accept_pairwise_secret` after verifying
the signature with the guest identity. The signature prevents the server, which forwards the offer,
from impersonating the guest; the secret is bound to both identities and to `info`.

Constants: `MAX_INFO_LENGTH = 4096` (max `info` and `aad`; HPKE limits `info` to < 64 KiB);
`PAIRWISE_SECRET_LENGTH = 32`; `XWING_PUBLIC_KEY_LENGTH = 1216` (`pq`).
Crate-internal labels (registered in `crate::domains`): `SEAL_LABEL = "coroom hpke v1\0"`,
`PAIRWISE_LABEL = "coroom pairwise v1\0"`, `PAIRWISE_EXPORT_CONTEXT = "coroom pairwise secret"`,
`XWING_SEED_SALT = "coroom xwing v1"` (`pq`), `XWING_KEY_SIGNATURE_LABEL = "coroom xwing key v1\0"` (`pq`).
`pq_key_message`, `pairwise_info`, `offer_message` are re-exported `pub(crate)` only for the
`domains` tests (`cfg(all(test, feature = "pq"))`).

Items: `PairwiseSecret = Zeroizing<[u8; 32]>` (wiped on drop). Wire prefix shared by `Sealed` and
`PairwiseOffer`: `kem_id (u16 BE) || len(enc) (u16 BE) || enc || tail`; parsing errors are
`Malformed` (short input or `enc` overrun) or `UnsupportedKem(id)`.

## hpke::error

`HpkeError` (Display in English): `InvalidPublicKey` (invalid peer public key), `BadKeySignature`
(published X-Wing key not signed by that identity), `BadOfferSignature` (pairwise offer not signed
by the initiator), `UnsupportedKem(u16)` (unknown or not compiled, feature `pq`), `Malformed`,
`TooLong` (`info` or `aad` > `MAX_INFO_LENGTH`), `OpenFailed` (other identity, other `info`/`aad` or
tampered data), `Crypto(String)` (internal HPKE failure).

## hpke::kem

- `Kem { X25519, XWing (pq) }`: KEM used to seal. `id()` HPKE KEM id; `from_id(id)` →
  `UnsupportedKem` if unknown.
- `RecipientKey`: seal recipient, always an identity, plus its X-Wing key if published.
  - `Identity([u8; 32])`: identity key only, X25519 KEM (classic fallback); constructor `identity(pk)`.
  - `XWing { identity, key: Box<[u8; 1216]> }` (pq): identity and its already-verified X-Wing key.
  - `from_signed_pq_key(identity, signed)` (pq): verifies `key (1216 B) || signature (64 B)` was signed
    by `identity` over `pq_key_message` and that the key parses as X-Wing. Errors: `Malformed`
    (length), `BadKeySignature`, `InvalidPublicKey`.
  - `identity_key()`, `kem()`. Debug shows the KEM and the identity SHA-256 fingerprint only.

## hpke::keys

- `x25519_public_key(identity) -> [u8; 32]`: X25519 (Montgomery) public key of an Ed25519 identity;
  `InvalidPublicKey` if not a valid Edwards point.
- `signed_pq_key(identity) -> Vec<u8>` (pq): the identity's X-Wing public key followed by its Ed25519
  signature (`key (1216 B) || signature (64 B)`), deterministic, for publishing; peers verify it with
  `RecipientKey::from_signed_pq_key`.
- `pq_key_message(identity, key)` (crate): `"coroom xwing key v1\0" || identity || key`.
- Private: `x25519_private` (identity scalar), `xwing_private` (HKDF seed), generic
  `public_key::<K>` (→ `InvalidPublicKey`) and `encapped_key::<K>` (→ `Malformed`).

## hpke::sealing

- `Sealed { kem, enc, ciphertext }`: encapsulation + ciphertext with tag. `to_bytes()` /
  `from_bytes()` use the shared wire prefix with the ciphertext as tail.
- `seal(recipient, info, aad, plaintext)`: HPKE base mode single-shot; HPKE info =
  `SEAL_LABEL || info`. `TooLong` on long `info`/`aad`.
- `open(identity, info, aad, sealed) -> Zeroizing<Vec<u8>>`: opens what was sealed to `identity` with
  the same `info` and `aad`; `Malformed` on bad `enc`, otherwise any failure is `OpenFailed`.
- Implementation: one generic helper per direction over the HPKE `Kem` trait, dispatched by KEM.

## hpke::pairwise

- `PairwiseOffer { kem, enc, signature: [u8; 64] }`: initiator offer, HPKE encapsulation to the other
  peer signed with its identity. `to_bytes()` = shared prefix with the signature as tail;
  `from_bytes()` requires exactly 64 trailing bytes (`Malformed`).
- `pairwise_info(initiator, responder, info)` (crate) = `"coroom pairwise v1\0" || initiator || responder || info`.
- `offer_message(kem, hpke_info, enc)` (crate) = `kem_id (u16 BE) || hpke_info || enc`: the signed message.
- `derive_pairwise_secret(identity, peer, info) -> (PairwiseOffer, PairwiseSecret)`: initiator side
  (guest): encapsulates to `peer`, exports `PAIRWISE_EXPORT_CONTEXT` (32 B), signs the offer. Each
  call gives a different secret (ephemeral encapsulation).
- `accept_pairwise_secret(identity, initiator, offer, info) -> PairwiseSecret`: receiver side (host):
  verifies the offer was signed by `initiator` (`BadOfferSignature`; also for wrong `info` or
  impostor), decapsulates (`Malformed` bad `enc`, `OpenFailed`) and exports the same secret. A third
  party accepting the offer does not get the same secret.
