# coroom-crypto: sframe, sframe::error, sframe::backend, sframe::ring, sframe::encrypt, sframe::decrypt

## sframe

Per-frame or per-packet media encryption with SFrame (RFC 9605).

Design:
- Suite `AES_256_GCM_SHA512_128` (value `0x0005` of the RFC registry) on the `sframe` crate (no
  `ring`, no OpenSSL). From it we use the key types with their derivation (§4.4.2, KID in the HKDF
  labels), the header (§4.3) and replay protection (§9.3). Encryption is done by **our own backend**
  plugged through the crate's `AeadEncrypt`/`AeadDecrypt`/`KeyDerivation` traits: RustCrypto
  HKDF-SHA512 (`hkdf` + `sha2`) to derive and `aws-lc-rs` AES-256-GCM (same provider `rustls`
  already uses) to encrypt. The `sframe` RustCrypto backend (`aes-gcm`) gives ~1.8 GB/s per direction
  on the reference CPU, i.e. 128 KB encrypt + decrypt in ~150 µs, right at the threshold of
  `docs/development/architecture.md` §2.3; with `aws-lc-rs` (AES-NI + PCLMULQDQ/AVX assembly) it is far below.
  The expanded AES key is stored in the secret, so key expansion is not redone per packet. The test
  `matches_the_rfc_9605_test_vector` checks the backend against the Appendix A vector.
- **Keys**: each sender has one base key per epoch from the MLS exporter (`RoomGroup::media_keys`):
  `export_secret("coroom sframe v1", leaf_index (u32 BE) || epoch (u64 BE), 32)`.
- **KID** = `(epoch & 0xFFFF) << 16 | leaf_index` (SFrame header varint): unique per sender and
  epoch; lets the last two epochs coexist during a rotation.
- **Counter** (CTR) per sender and epoch, automatic and shared by all `FrameEncryptor`s of the same
  ring: (key, KID, CTR) never repeats.
- **Track**: travels as one byte of SFrame *metadata*, in clear and authenticated. Wire format:
  `SFrame header || track || ciphertext || tag (16 B)`; AAD = `header || track`, exactly RFC 9605
  §4.4.3 `header + metadata`. (The crate's high-level API puts metadata *before* the header in the
  AAD, so its key and buffer API is used instead, which follows the RFC order.)
- **No hot-path allocations**: `encrypt_into`/`decrypt_into` write into a caller-owned reused
  `Vec<u8>` (grows only the first time), encrypting/decrypting in place with a single copy of the
  content. Usable per frame or per packet on the send thread.
- **Rotation**: `MediaKeyRing` is shared (`Clone`) between the control thread, which installs new
  epochs, and the send/receive threads; each encryptor/decryptor checks an atomic generation counter
  per call and only takes the lock when it changed.

Constants: `CIPHER_SUITE = AesGcm256Sha512`; `MEDIA_KEY_LENGTH = 32` (base key from the MLS
exporter); `MAX_LEAF_INDEX = 0xFFFF` (highest leaf fitting in the KID); `REPLAY_WINDOW = 128`
(out-of-order counters accepted per KID before one is rejected as an old replay); `TAG_LENGTH = 16`;
`TRACK_LENGTH = 1`; `MAX_HEADER_LENGTH = 1 + 8 + 8` (config byte + KID and CTR up to 8 bytes each);
`MAX_OVERHEAD = MAX_HEADER_LENGTH + TRACK_LENGTH + TAG_LENGTH` (max bytes SFrame adds per frame);
`RETAINED_EPOCHS = 2`.

Items:
- `MediaKey = Zeroizing<[u8; 32]>`: a sender's base key for one epoch; wiped on drop.
- `media_key_context(leaf, epoch) -> [u8; 12]`: MLS exporter context `leaf (u32 BE) || epoch (u64 BE)`.
- `key_id(epoch, leaf) -> u64`: SFrame KID of a sender in an epoch.
- `FrameInfo { sender_leaf, epoch, track, counter }`: what a decrypted packet says about itself.
- `DecryptedFrame { sender_leaf, epoch, track, payload }`: decrypted packet with an owned buffer.

## sframe::error

`MediaError` (Display in English):

| variant | meaning |
|---|---|
| `LeafOutOfRange(u32)` | leaf does not fit in the KID |
| `EpochNotNewer { epoch, newest }` | epochs must be installed in increasing order |
| `EpochCollision(u64)` | new epoch shares the low 16 bits with the previous one; KIDs would collide |
| `NoSendingKey(u32)` | no key installed for this leaf to send |
| `NoOwnLeaf` | the ring's own leaf is not set yet; nothing can be sent |
| `OwnLeafSet { own, wanted }` | the own leaf is already set to another leaf |
| `CounterExhausted` | epoch counter exhausted (needs a new epoch) |
| `Malformed` | no valid SFrame header or too short |
| `UnknownKey(u64)` | KID belongs to no installed epoch |
| `Replay { key_id, counter }` | counter already received or too old for the window |
| `Authentication` | tag mismatch: tampered or not from this key |
| `Crypto(String)` | internal `sframe` crate failure |

## sframe::backend (private)

- `SframeSecret`: per-KID secret (`sframe_key` already expanded for AES as `LessSafeKey`, and
  `sframe_salt`, zeroized). Nonce per RFC 9605 §4.4.3: `sframe_salt XOR CTR` (counter right-aligned).
- `AwsLcAead`: `aws-lc-rs` AES-256-GCM; only accepts `CIPHER_SUITE`.
- `HkdfSha512`: RFC 9605 §4.4.2 derivation: `HKDF-Extract("", base_key)` then `HKDF-Expand` with labels
  `"SFrame 1.0 Secret key " || KID || suite` and `"SFrame 1.0 Secret salt " || …`.
- `EncryptionKey` / `DecryptionKey`: `sframe` generic key types over this backend.

## sframe::ring

`MediaKeyRing`: key ring holding the last two installed epochs, one key per sender, and the own
leaf (the member this ring sends as). Cheap to clone; all clones share state. A poisoned lock is recovered (state stays consistent: each install replaces
whole entries).
- `new()` / `Default`: empty ring.
- `install_epoch(epoch, &[(leaf, MediaKey)])`: installs the base keys of `epoch` (one per leaf, from
  `RoomGroup::media_keys`). Must be newer than the last installed (`EpochNotNewer`), must not collide
  in the low 16 bits (`EpochCollision`), leaves ≤ `MAX_LEAF_INDEX` (`LeafOutOfRange`). Drops the
  oldest epoch beyond two and bumps the generation counter.
- `set_own_leaf(leaf)`: sets the own leaf, once (learned when creating or joining the MLS group).
  Setting the same leaf again is accepted; another one is `OwnLeafSet`, so nothing can send as
  another member; above `MAX_LEAF_INDEX` is `LeafOutOfRange`. Bumps the generation counter, so the
  encryptors made before pick it up. Until it is set there is no own leaf: never 0, which is the
  host's.
- `own_leaf()`: the own leaf, `None` until set.
- `epochs()`: installed epochs, oldest to newest.
- `encryptor()`: encryptor sending as the ring's own leaf with the newest epoch in which it has a
  key; it follows the own leaf, so one made before the leaf is known sends from it once it is set.
- `decryptor()`: decryptor for packets from all senders of the installed epochs.

## sframe::encrypt

`FrameEncryptor`: a sender's encryptor; one counter per (sender, epoch) shared with the ring, so two
encryptors of the same sender never reuse a counter.
- `epoch()`: epoch it currently encrypts with, if it has a key.
- `encrypt_into(track, frame, out) -> counter`: encrypts into `out` (content replaced, capacity
  reused). Errors: `NoOwnLeaf`, `NoSendingKey`, `CounterExhausted` (counter reached `u64::MAX`).
- `encrypt(track, frame)`: same with a new buffer (capacity `frame.len() + MAX_OVERHEAD`).
- `seal` (private): writes `header || metadata || ciphertext || tag` with AAD = `header || metadata`.

## sframe::decrypt

`FrameDecryptor`: decrypts packets from all senders with a per-KID anti-replay window. On generation
change it re-snapshots installed epochs and drops replay state of retired KIDs.
- `decrypt_into(data, out) -> (FrameInfo, &[u8])`: decrypts into `out` (content replaced, capacity
  reused); the returned payload is all of `out`. Order: header parse (`Malformed`), length check
  (`Malformed`), KID lookup (`UnknownKey`), replay screen (`Replay`), AEAD open (`Authentication`).
  The counter is recorded only once the packet authenticated (a tampered packet does not consume it).
- `decrypt(data) -> DecryptedFrame`: same with a new buffer.
