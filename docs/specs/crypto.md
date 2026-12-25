# coroom-crypto

## overview

coroom cryptography: identity, MLS, SFrame and HPKE (`docs/development/architecture-network.md`). The crate does no
network IO and depends on no other workspace crate (`docs/development/architecture.md` §5).

| module | content |
|---|---|
| `identity` | each peer's Ed25519 `Identity`, its fingerprint and where it is stored (`KeyringStore`, `FileStore`) |
| `credentials` | each server's session token, `CredentialStore` |
| `safety` | the 60-digit `SafetyNumber` two friends compare |
| `mls` | the room MLS group (RFC 9420), `RoomGroup` |
| `sframe` | per-frame or per-packet media encryption (RFC 9605), `MediaKeyRing` |
| `hpke` | pairwise sealing and secrets (RFC 9180), X-Wing behind feature `pq` |
| `chat` | room chat encryption with the MLS epoch chat key (`ChatRing`), and the sealing of each chat picture with a key of its own |
| `input` | guest input encryption with the pairwise secret (`InputCipher`) |
| `domains` | registry of every domain label and signature domain, with the uniqueness tests of the security review |
| `hybrid` (feature `pq-sign`) | hybrid Ed25519 + ML-DSA-65 identity signature |
| `sealed` | `SealKey`, `SealedFile` |

Cost is measured by the `criterion` benches (`benches/e2ee.rs`) and by the gates of
`docs/development/architecture.md` §2.3 (`tests/gates.rs`, `cargo test --release -p coroom-crypto -- --ignored`).

Items carry no doc comments; documentation lives in this spec. Crate-root re-exports (unchanged):
`ChatCryptoError, ChatKey, ChatKind, ChatRing`, `CredentialStore`, identity items
(`FileStore, Identity, IdentityError, IdentityStore, KeyringStore, PUBLIC_KEY_LENGTH,
SIGNATURE_LENGTH, StoreError, sha256, sha256_fingerprint, verify_signature`),
`InputCipher, InputCryptoError`, `KeyPackageBundle, Member, MembershipChange, MlsError, Processed,
RoomGroup`, `SafetyNumber`, `SealKey, SealedFile`, `DecryptedFrame, FrameDecryptor, FrameEncryptor,
FrameInfo, MediaError, MediaKey, MediaKeyRing`.

## Cargo features

| feature | default | meaning |
|---|---|---|
| `pq` (`hpke/mlkem`) | yes | post-quantum hybrid KEM X-Wing (X25519 + ML-KEM-768) for HPKE; without it, plain X25519 |
| `pq-sign` (`dep:ml-dsa`) | no | hybrid identity signature (Ed25519 + ML-DSA-65, FIPS 204), under evaluation: the ML-DSA key is derived from the identity (`Identity::pq_signing_key`). No wire protocol uses it yet; see `docs/development/security.md` |

## Modules

- [mls](crypto/mls.md): `mls`, `mls::error`, `mls::signer`, `mls::key_package`, `mls::room`, `mls::room_state`
- [sframe](crypto/sframe.md): `sframe`, `sframe::error`, `sframe::backend`, `sframe::ring`, `sframe::encrypt`, `sframe::decrypt`
- [hpke](crypto/hpke.md): `hpke`, `hpke::error`, `hpke::kem`, `hpke::keys`, `hpke::sealing`, `hpke::pairwise`
- [identity](crypto/identity.md): `identity`, `identity::error`, `identity::store`, `identity::keyring_store`
- [credentials](crypto/credentials.md): `credentials`
- [sealed](crypto/sealed.md): `sealed`
- [safety](crypto/safety.md): `safety`
- [chat](crypto/chat.md): `chat`, `chat::error`, `chat::key`, `chat::ring`, `chat::image`
- [input](crypto/input.md): `input`, `input::error`, `input::cipher`, `input::window`
- [domains](crypto/domains.md): `domains`, `domains::signature`
- [hybrid](crypto/hybrid.md): `hybrid`, `hybrid::keys`, `hybrid::sign`
- [tests](crypto/tests.md): `tests/gates`, `tests`
- [benches](crypto/benches.md): `benches`
